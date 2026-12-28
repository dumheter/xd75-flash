//! The Atmel "FLIP" flavour of USB DFU, spoken by the bootloader in the
//! ATmega32U4. Atmel application note doc7618 describes it; the order of the
//! commands follows dfu-programmer, which the QMK build uses on Linux.

use std::fmt;
use std::time::{Duration, Instant};

const DNLOAD: u8 = 1;
const UPLOAD: u8 = 2;
const GETSTATUS: u8 = 3;
const CLRSTATUS: u8 = 4;
const ABORT: u8 = 6;

const STATUS_OK: u8 = 0;
const STATUS_FILE: u8 = 2;
const STATUS_WRITE: u8 = 3;
const STATUS_NOT_DONE: u8 = 9;
const STATE_IDLE: u8 = 2;
const STATE_BUSY: u8 = 4;
const STATE_ERROR: u8 = 10;

/// Most data that one transfer may carry.
pub const BLOCK: usize = 0x400;
const HEADER: usize = 32;
const SUFFIX: usize = 16;

/// Manufacturer, family, product and revision of the ATmega32U4.
pub const SIGNATURE: [u8; 4] = [0x58, 0x1E, 0x95, 0x87];

/// A failed USB transfer.
#[derive(Debug, Clone)]
pub struct UsbError {
    /// The device refused the request, as opposed to not answering.
    pub stalled: bool,
    pub message: String,
}

impl fmt::Display for UsbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

/// Sends class requests to the DFU interface.
pub trait Transport {
    fn control_out(&mut self, request: u8, value: u16, data: &[u8]) -> Result<(), UsbError>;
    fn control_in(&mut self, request: u8, value: u16, buffer: &mut [u8]) -> Result<usize, UsbError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Status {
    status: u8,
    state: u8,
}

pub struct Bootloader<'a> {
    usb: &'a mut dyn Transport,
    transaction: u16,
}

type Result<T, E = String> = std::result::Result<T, E>;

impl<'a> Bootloader<'a> {
    pub fn new(usb: &'a mut dyn Transport) -> Result<Self> {
        let mut this = Self { usb, transaction: 0 };
        this.make_idle()?;
        Ok(this)
    }

    fn make_idle(&mut self) -> Result<()> {
        let mut last = None;
        for _ in 0..4 {
            match self.status() {
                Ok(Status { state: STATE_IDLE, status: STATUS_OK }) => return Ok(()),
                Ok(Status { state, status }) => {
                    last = Some(format!("status {status}, state {state}"));
                    let request = if state == STATE_ERROR || status != STATUS_OK { CLRSTATUS } else { ABORT };
                    let _ = self.usb.control_out(request, 0, &[]);
                }
                Err(e) => {
                    last = Some(e);
                    let _ = self.usb.control_out(CLRSTATUS, 0, &[]);
                }
            }
        }
        Err(format!("The keyboard's bootloader does not respond properly ({}). Unplug the keyboard, plug it in and try again", last.unwrap_or_default()))
    }

    fn status(&mut self) -> Result<Status> {
        let mut buffer = [0; 6];
        let n = self.usb.control_in(GETSTATUS, 0, &mut buffer).map_err(|e| e.message)?;
        if n < 6 {
            return Err(format!("the status reply has {n} bytes instead of 6"));
        }
        Ok(Status { status: buffer[0], state: buffer[4] })
    }

    fn download(&mut self, data: &[u8]) -> Result<(), UsbError> {
        let value = self.transaction;
        self.transaction = value.wrapping_add(1);
        self.usb.control_out(DNLOAD, value, data)
    }

    fn upload(&mut self, buffer: &mut [u8]) -> Result<usize, UsbError> {
        let value = self.transaction;
        self.transaction = value.wrapping_add(1);
        self.usb.control_in(UPLOAD, value, buffer)
    }

    /// Sends a command and checks that the bootloader accepted it.
    fn command(&mut self, what: &str, data: &[u8]) -> Result<()> {
        let sent = self.download(data);
        self.finish(what, sent)
    }

    fn finish(&mut self, what: &str, sent: Result<(), UsbError>) -> Result<()> {
        if let Err(e) = &sent
            && !e.stalled
        {
            return Err(format!("Could not {what}: {e}"));
        }
        let status = self.status().map_err(|e| format!("Could not {what}: {e}"))?;
        if sent.is_ok() && status.status == STATUS_OK {
            return Ok(());
        }
        let _ = self.usb.control_out(CLRSTATUS, 0, &[]);
        Err(match status.status {
            STATUS_FILE | STATUS_WRITE => format!("Could not {what}: the memory is protected"),
            code => format!("Could not {what}: the bootloader answered with error {code}"),
        })
    }

    fn read_byte(&mut self, what: &str, group: u8, index: u8) -> Result<u8> {
        self.command(what, &[5, group, index])?;
        let mut byte = [0];
        match self.upload(&mut byte) {
            Ok(1) => Ok(byte[0]),
            Ok(_) => Err(format!("Could not {what}: no answer")),
            Err(e) => Err(format!("Could not {what}: {e}")),
        }
    }

    /// Makes sure that this is the chip we have firmware for.
    pub fn identify(&mut self) -> Result<()> {
        let mut signature = [0; 4];
        for (byte, index) in signature.iter_mut().zip([0x30, 0x31, 0x60, 0x61]) {
            *byte = self.read_byte("identify the chip", 1, index)?;
        }
        if signature != SIGNATURE {
            return Err(format!("This is not an XD75: its chip identifies itself as {signature:02X?}, not as an ATmega32U4 {SIGNATURE:02X?}"));
        }
        Ok(())
    }

    fn select_first_page(&mut self) -> Result<()> {
        self.command("select the memory", &[6, 3, 0, 0])
    }

    pub fn erase(&mut self) -> Result<()> {
        self.download(&[4, 0, 0xFF]).map_err(|e| format!("Could not erase the memory: {e}"))?;
        // Some bootloaders answer when they are done, others say "busy".
        let start = Instant::now();
        let mut failures = 0;
        loop {
            match self.status() {
                Ok(Status { status: STATUS_OK, .. }) => return Ok(()),
                Ok(Status { status: STATUS_NOT_DONE, state: STATE_BUSY }) => std::thread::sleep(Duration::from_millis(50)),
                Ok(Status { status, .. }) => return Err(format!("Could not erase the memory: the bootloader answered with error {status}")),
                Err(e) => {
                    failures += 1;
                    if failures >= 10 {
                        return Err(format!("Could not erase the memory: {e}"));
                    }
                    let _ = self.usb.control_out(CLRSTATUS, 0, &[]);
                }
            }
            if start.elapsed() > Duration::from_secs(20) {
                return Err("Could not erase the memory within 20 seconds".into());
            }
        }
    }

    /// Writes to erased memory, starting at address 0.
    pub fn write(&mut self, image: &[u8], mut progress: impl FnMut(f32)) -> Result<()> {
        self.select_first_page()?;
        for (i, block) in image.chunks(BLOCK).enumerate() {
            let start = i * BLOCK;
            progress(start as f32 / image.len() as f32);
            if block.iter().all(|b| *b == 0xFF) {
                continue; // erased memory already looks like this
            }
            let mut data = block.to_vec();
            if data.len() % 2 != 0 {
                data.push(0xFF); // the chip writes words
            }
            let end = start + data.len() - 1;
            let mut message = vec![0; HEADER];
            message[0] = 1;
            message[2..6].copy_from_slice(&[(start >> 8) as u8, start as u8, (end >> 8) as u8, end as u8]);
            message.extend(&data);
            message.extend(suffix());
            self.command(&format!("write the memory at 0x{start:04X}"), &message)?;
        }
        progress(1.0);
        Ok(())
    }

    /// Reads from address 0. Atmel's bootloader refuses this until the memory
    /// has been erased, so that nobody can copy the firmware.
    pub fn read(&mut self, length: usize, mut progress: impl FnMut(f32)) -> Result<Vec<u8>> {
        self.select_first_page()?;
        let mut image = vec![0; length];
        for (i, block) in image.chunks_mut(BLOCK).enumerate() {
            let start = i * BLOCK;
            progress(start as f32 / length as f32);
            let end = start + block.len() - 1;
            let what = format!("read the memory at 0x{start:04X}");
            let sent = self.download(&[3, 0, (start >> 8) as u8, start as u8, (end >> 8) as u8, end as u8]);
            if sent.is_err() {
                self.finish(&what, sent)?;
            }
            match self.upload(block) {
                Ok(n) if n == block.len() => {}
                Ok(n) => return Err(format!("Could not {what}: got {n} of {} bytes", block.len())),
                Err(e) => {
                    self.finish(&what, Err(e))?;
                }
            }
        }
        progress(1.0);
        Ok(image)
    }

    /// Leaves flash mode and starts the firmware.
    pub fn launch(&mut self) -> Result<()> {
        self.download(&[4, 3, 0]).map_err(|e| format!("Could not start the firmware: {e}"))?;
        // The chip resets on this one, often before it has answered.
        let _ = self.download(&[]);
        Ok(())
    }
}

/// The DFU file suffix. The bootloader skips it without looking.
fn suffix() -> [u8; SUFFIX] {
    let mut suffix = [0xFF; SUFFIX];
    suffix[6..12].copy_from_slice(&[0x10, 0x01, b'U', b'F', b'D', SUFFIX as u8]);
    suffix
}
