//! Finding the keyboard in flash mode on Windows, talking to it through WinUSB,
//! and installing that driver.
//!
//! WinUSB is part of Windows, but Windows does not know that the bootloader
//! wants it. `install_driver` does what Device Manager does for "Let me pick
//! from a list of available drivers": it selects the signed "WinUsb Device" from
//! Windows' own `winusb.inf`, so nothing is downloaded and no certificate added.

use crate::dfu::{Transport, UsbError};
use crate::flasher::{Backend, Presence};
use std::mem::size_of;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
use windows_sys::Win32::Devices::Usb::*;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::core::{GUID, w};

/// Marks our device interface, so that the bootloader can be opened by it.
const INTERFACE: GUID = GUID::from_u128(0x6d1c0b5e_2f0b_4d7a_9b1e_7d75f1a5c0de);
const INTERFACE_TEXT: &str = "{6D1C0B5E-2F0B-4D7A-9B1E-7D75F1A5C0DE}";
/// "Universal Serial Bus devices", the class of WinUSB devices.
const USB_DEVICE_CLASS: GUID = GUID::from_u128(0x88bae032_5a81_49f0_bc3d_a4ff138216d6);
const USB_DEVICE_CLASS_TEXT: &str = "{88BAE032-5A81-49F0-BC3D-A4FF138216D6}";
const DRIVER_NAME: &str = "WinUsb Device";

/// Exit codes of the elevated copy of this program, beside Windows' own.
const EXIT_NO_DEVICE: u32 = 0x2000_0001;
const EXIT_NO_DRIVER: u32 = 0x2000_0002;
const EXIT_WRONG_DEVICE: u32 = 0x2000_0003;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn from_wide(text: &[u16]) -> String {
    String::from_utf16_lossy(&text[..text.iter().position(|c| *c == 0).unwrap_or(text.len())])
}

fn last_error() -> u32 {
    unsafe { GetLastError() }
}

fn error_text(code: u32) -> String {
    let text = std::io::Error::from_raw_os_error(code as i32).to_string();
    text.trim_end_matches('.').to_owned()
}

struct DeviceSet(HDEVINFO);

impl Drop for DeviceSet {
    fn drop(&mut self) {
        unsafe { SetupDiDestroyDeviceInfoList(self.0) };
    }
}

impl DeviceSet {
    fn open(class: Option<&GUID>, enumerator: Option<&str>, flags: u32) -> Result<Self, u32> {
        let enumerator = enumerator.map(wide);
        let handle = unsafe {
            SetupDiGetClassDevsW(class.map_or(null(), |c| c), enumerator.as_ref().map_or(null(), |e| e.as_ptr()), null_mut(), flags | DIGCF_PRESENT)
        };
        if handle == INVALID_HANDLE_VALUE as HDEVINFO { Err(last_error()) } else { Ok(Self(handle)) }
    }

    fn devices(&self) -> impl Iterator<Item = SP_DEVINFO_DATA> {
        (0..).map_while(|i| {
            let mut info = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            (unsafe { SetupDiEnumDeviceInfo(self.0, i, &mut info) } != 0).then_some(info)
        })
    }

    fn matches(&self, device: &SP_DEVINFO_DATA, vendor: u16, product: u16) -> bool {
        let mut buffer = [0u16; 512];
        let ok = unsafe { SetupDiGetDeviceInstanceIdW(self.0, device, buffer.as_mut_ptr(), buffer.len() as u32, null_mut()) };
        // Interfaces of a composite device have "&MI_00" here: those are not it.
        ok != 0 && from_wide(&buffer).to_ascii_uppercase().starts_with(&format!("USB\\VID_{vendor:04X}&PID_{product:04X}\\"))
    }

    fn text_property(&self, device: &SP_DEVINFO_DATA, property: u32) -> Option<String> {
        let mut buffer = [0u16; 256];
        let ok = unsafe {
            SetupDiGetDeviceRegistryPropertyW(self.0, device, property, null_mut(), buffer.as_mut_ptr().cast(), size_of_val(&buffer) as u32, null_mut())
        };
        (ok != 0).then(|| from_wide(&buffer)).filter(|t| !t.is_empty())
    }

    /// The path to open the first interface of a device with.
    fn interface_path(&self, device: &SP_DEVINFO_DATA, class: &GUID) -> Option<Vec<u16>> {
        #[repr(C)]
        struct Detail {
            head: SP_DEVICE_INTERFACE_DETAIL_DATA_W,
            rest: [u16; 1024],
        }
        let mut interface = SP_DEVICE_INTERFACE_DATA { cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
        let mut detail = Detail { head: Default::default(), rest: [0; 1024] };
        detail.head.cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
        unsafe {
            if SetupDiEnumDeviceInterfaces(self.0, device, class, 0, &mut interface) == 0
                || SetupDiGetDeviceInterfaceDetailW(self.0, &interface, (&raw mut detail).cast(), size_of::<Detail>() as u32, null_mut(), null_mut()) == 0
            {
                return None;
            }
            let path = (&raw const detail).byte_add(std::mem::offset_of!(SP_DEVICE_INTERFACE_DETAIL_DATA_W, DevicePath)).cast::<u16>();
            let room = (size_of::<Detail>() - 4) / 2;
            Some((0..room).map(|i| *path.add(i)).take_while(|c| *c != 0).chain([0]).collect())
        }
    }
}

/// Whether a driver may be replaced. Anything else means that the user entered
/// the ID of some other device, which must be left alone.
fn is_replaceable(driver: Option<&str>) -> bool {
    driver.is_none_or(|d| d.to_ascii_lowercase().starts_with("libusb"))
}

/// The real USB port.
pub struct Usb;

impl Backend for Usb {
    fn look(&mut self, vendor: u16, product: u16) -> Result<Presence, String> {
        let set = DeviceSet::open(None, Some("USB"), DIGCF_ALLCLASSES).map_err(|e| format!("Could not list the USB devices: {}", error_text(e)))?;
        let Some(device) = set.devices().find(|d| set.matches(d, vendor, product)) else {
            return Ok(Presence::Absent);
        };
        Ok(match set.text_property(&device, SPDRP_SERVICE) {
            Some(service) if service.eq_ignore_ascii_case("WinUSB") => Presence::Ready,
            service if is_replaceable(service.as_deref()) => Presence::NeedsDriver(service),
            service => Presence::OtherDevice(service.unwrap_or_default()),
        })
    }

    fn open(&mut self, vendor: u16, product: u16) -> Result<Box<dyn Transport>, String> {
        let mut problem = "it has no interface to open".to_owned();
        for class in [INTERFACE, GUID_DEVINTERFACE_USB_DEVICE] {
            let Ok(set) = DeviceSet::open(Some(&class), None, DIGCF_DEVICEINTERFACE) else { continue };
            let Some(device) = set.devices().find(|d| set.matches(d, vendor, product)) else { continue };
            let Some(path) = set.interface_path(&device, &class) else { continue };
            match WinUsb::open(&path) {
                Ok(usb) => return Ok(Box::new(usb)),
                Err(e) => problem = e,
            }
        }
        Err(format!("Could not connect to the keyboard: {problem}"))
    }

    fn install_driver(&mut self, vendor: u16, product: u16) -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let file: Vec<u16> = std::os::windows::ffi::OsStrExt::encode_wide(exe.as_os_str()).chain([0]).collect();
        let arguments = wide(&format!("{INSTALL_ARGUMENT} {vendor:04X} {product:04X}"));
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI,
            lpVerb: w!("runas"),
            lpFile: file.as_ptr(),
            lpParameters: arguments.as_ptr(),
            ..Default::default()
        };
        let code = unsafe {
            if ShellExecuteExW(&mut info) == 0 {
                last_error()
            } else {
                let mut code = 0;
                WaitForSingleObject(info.hProcess, INFINITE);
                GetExitCodeProcess(info.hProcess, &mut code);
                CloseHandle(info.hProcess);
                code
            }
        };
        match code {
            0 => Ok(()),
            ERROR_CANCELLED => Err("Windows did not get permission to install the driver. Try again, and answer Yes".into()),
            EXIT_NO_DEVICE => Err("The keyboard left flash mode before the driver was installed. Put it in flash mode and try again".into()),
            EXIT_NO_DRIVER => Err("Windows' own USB driver (winusb.inf) was not found. The free tool Zadig (zadig.akeo.ie) can install it instead".into()),
            EXIT_WRONG_DEVICE => Err("Another device has this USB ID. Check the bootloader ID in the USB tab".into()),
            code => Err(format!("Could not install the driver: {} (0x{code:08X}). The free tool Zadig (zadig.akeo.ie) can install it instead", error_text(code))),
        }
    }
}

pub const INSTALL_ARGUMENT: &str = "--install-driver";

/// What the elevated copy of this program does. Returns its exit code.
pub fn install_driver_elevated(vendor: u16, product: u16) -> u32 {
    install(vendor, product).err().unwrap_or(0)
}

fn check(ok: i32) -> Result<(), u32> {
    // Not every failure sets an error code, and 0 would look like success.
    if ok != 0 { Ok(()) } else { Err(last_error().max(1)) }
}

fn install(vendor: u16, product: u16) -> Result<(), u32> {
    let set = DeviceSet::open(None, Some("USB"), DIGCF_ALLCLASSES)?;
    let mut device = set.devices().find(|d| set.matches(d, vendor, product)).ok_or(EXIT_NO_DEVICE)?;
    let service = set.text_property(&device, SPDRP_SERVICE);
    if !is_replaceable(service.as_deref()) && !service.is_some_and(|s| s.eq_ignore_ascii_case("WinUSB")) {
        return Err(EXIT_WRONG_DEVICE);
    }

    set_interface_guid(&set, &device)?;
    // A list of class drivers only has drivers of the device's own class.
    let class = wide(USB_DEVICE_CLASS_TEXT);
    check(unsafe { SetupDiSetDeviceRegistryPropertyW(set.0, &mut device, SPDRP_CLASSGUID, class.as_ptr().cast(), 2 * class.len() as u32) })?;
    device.ClassGuid = USB_DEVICE_CLASS;

    let mut driver = find_driver(set.0, &mut device)?.ok_or(EXIT_NO_DRIVER)?;
    unsafe {
        check(SetupDiSetSelectedDriverW(set.0, &mut device, &mut driver))?;
        let mut reboot = 0;
        check(DiInstallDevice(null_mut(), set.0, &device, &driver, 0, &mut reboot))?;
    }
    Ok(())
}

/// Makes WinUSB offer our interface once it runs the device.
fn set_interface_guid(set: &DeviceSet, device: &SP_DEVINFO_DATA) -> Result<(), u32> {
    unsafe {
        let key = SetupDiCreateDevRegKeyW(set.0, device, DICS_FLAG_GLOBAL, 0, DIREG_DEV, null(), null());
        if key == INVALID_HANDLE_VALUE {
            return Err(last_error().max(1));
        }
        let mut guids = wide(INTERFACE_TEXT);
        guids.push(0); // a list of strings ends with an empty one
        let result = RegSetValueExW(key, w!("DeviceInterfaceGUIDs"), 0, REG_MULTI_SZ, guids.as_ptr().cast(), 2 * guids.len() as u32);
        RegCloseKey(key);
        if result == ERROR_SUCCESS { Ok(()) } else { Err(result) }
    }
}

/// Finds "WinUsb Device" in Windows' winusb.inf, for a device or, if `device`
/// is null, for the class of the set.
fn find_driver(set: HDEVINFO, device: *mut SP_DEVINFO_DATA) -> Result<Option<SP_DRVINFO_DATA_V2_W>, u32> {
    unsafe {
        let mut params = SP_DEVINSTALL_PARAMS_W { cbSize: size_of::<SP_DEVINSTALL_PARAMS_W>() as u32, ..Default::default() };
        check(SetupDiGetDeviceInstallParamsW(set, device, &mut params))?;
        params.Flags |= DI_ENUMSINGLEINF | DI_QUIETINSTALL;
        params.FlagsEx |= DI_FLAGSEX_ALLOWEXCLUDEDDRVS;
        let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let inf = wide(&format!(r"{windows}\INF\winusb.inf"));
        params.DriverPath[..inf.len()].copy_from_slice(&inf);
        check(SetupDiSetDeviceInstallParamsW(set, device, &params))?;
        check(SetupDiBuildDriverInfoList(set, device, SPDIT_CLASSDRIVER))?;
        let driver = (0..).map_while(|i| {
            let mut driver = SP_DRVINFO_DATA_V2_W { cbSize: size_of::<SP_DRVINFO_DATA_V2_W>() as u32, ..Default::default() };
            (SetupDiEnumDriverInfoW(set, device, SPDIT_CLASSDRIVER, i, &mut driver) != 0).then_some(driver)
        });
        // The name is not translated in any language of Windows.
        Ok(driver.into_iter().find(|d| {
            let name = d.Description;
            from_wide(&name).eq_ignore_ascii_case(DRIVER_NAME)
        }))
    }
}

/// Whether this Windows has the driver that `install_driver` installs. Changes
/// nothing, and needs no administrator rights.
pub fn driver_is_available() -> Result<bool, String> {
    let set = DeviceSet(unsafe { SetupDiCreateDeviceInfoList(&USB_DEVICE_CLASS, null_mut()) });
    find_driver(set.0, null_mut()).map(|d| d.is_some()).map_err(error_text)
}

struct WinUsb {
    file: HANDLE,
    usb: WINUSB_INTERFACE_HANDLE,
}

// The handles belong to this struct alone, and Windows allows any thread.
unsafe impl Send for WinUsb {}

impl WinUsb {
    fn open(path: &[u16]) -> Result<Self, String> {
        unsafe {
            let file = CreateFileW(path.as_ptr(), GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, FILE_FLAG_OVERLAPPED, null_mut());
            if file == INVALID_HANDLE_VALUE {
                return Err(match last_error() {
                    ERROR_ACCESS_DENIED => "another program is using it".into(),
                    code => error_text(code),
                });
            }
            let mut usb = Default::default();
            if WinUsb_Initialize(file, &mut usb) == 0 {
                let error = error_text(last_error());
                CloseHandle(file);
                return Err(error);
            }
            // Erasing can take longer than the 5 seconds that are the default.
            let timeout = 20_000u32;
            WinUsb_SetPipePolicy(usb, 0, PIPE_TRANSFER_TIMEOUT, 4, (&raw const timeout).cast());
            Ok(Self { file, usb })
        }
    }

    fn transfer(&mut self, kind: u8, request: u8, value: u16, data: *mut u8, length: usize) -> Result<usize, UsbError> {
        // The bootloader has one interface, number 0.
        let setup = WINUSB_SETUP_PACKET { RequestType: kind, Request: request, Value: value, Index: 0, Length: length as u16 };
        let mut done = 0;
        if unsafe { WinUsb_ControlTransfer(self.usb, setup, data, length as u32, &mut done, null()) } != 0 {
            return Ok(done as usize);
        }
        let code = last_error();
        Err(UsbError {
            stalled: code == ERROR_GEN_FAILURE,
            message: match code {
                ERROR_GEN_FAILURE => "the keyboard refused the request".into(),
                ERROR_SEM_TIMEOUT => "the keyboard did not answer in time".into(),
                ERROR_BAD_COMMAND | ERROR_DEVICE_NOT_CONNECTED | ERROR_FILE_NOT_FOUND | ERROR_NO_SUCH_DEVICE => "the keyboard was disconnected".into(),
                code => error_text(code),
            },
        })
    }
}

impl Transport for WinUsb {
    fn control_out(&mut self, request: u8, value: u16, data: &[u8]) -> Result<(), UsbError> {
        // Windows only reads from the buffer for this direction.
        self.transfer(0x21, request, value, data.as_ptr().cast_mut(), data.len()).map(|_| ())
    }

    fn control_in(&mut self, request: u8, value: u16, buffer: &mut [u8]) -> Result<usize, UsbError> {
        self.transfer(0xA1, request, value, buffer.as_mut_ptr(), buffer.len())
    }
}

impl Drop for WinUsb {
    fn drop(&mut self) {
        unsafe {
            WinUsb_Free(self.usb);
            CloseHandle(self.file);
        }
    }
}
