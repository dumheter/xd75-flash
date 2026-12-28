//! A keyboard in the emulator, with Atmel's real bootloader, as the app sees it.

use crate::emulator::{Avr, UsbFault};
use std::path::Path;
use std::sync::{Arc, Mutex};
use xd75_flash::dfu::{Transport, UsbError};
use xd75_flash::flasher::{Backend, Presence};

const DFU: (u16, u16) = (0x03EB, 0x2FF4);
pub const KEYBOARD: (u16, u16) = (0xCDCD, 0x7575);

pub struct Emulated(pub Arc<Mutex<Avr>>);

impl Backend for Emulated {
    fn look(&mut self, vendor: u16, product: u16) -> Result<Presence, String> {
        let mut avr = self.0.lock().unwrap();
        avr.run_ms(50);
        let id = if avr.in_bootloader() { DFU } else { KEYBOARD };
        Ok(if avr.is_attached() && (vendor, product) == id { Presence::Ready } else { Presence::Absent })
    }

    fn open(&mut self, vendor: u16, product: u16) -> Result<Box<dyn Transport>, String> {
        let mut avr = self.0.lock().unwrap();
        avr.enumerate().map_err(|e| format!("{e:?}"))?;
        let device = avr.descriptor(1, 0, 0, 18).unwrap();
        assert_eq!(device[8..12], [vendor as u8, (vendor >> 8) as u8, product as u8, (product >> 8) as u8]);
        Ok(Box::new(Emulated(Arc::clone(&self.0))))
    }

    fn install_driver(&mut self, _: u16, _: u16) -> Result<(), String> {
        unreachable!()
    }
}

fn usb_error(fault: UsbFault) -> UsbError {
    UsbError { stalled: fault == UsbFault::Stall, message: format!("{fault:?}") }
}

impl Transport for Emulated {
    fn control_out(&mut self, request: u8, value: u16, data: &[u8]) -> Result<(), UsbError> {
        let ([v0, v1], [n0, n1]) = (value.to_le_bytes(), (data.len() as u16).to_le_bytes());
        self.0.lock().unwrap().control([0x21, request, v0, v1, 0, 0, n0, n1], data).map(|_| ()).map_err(usb_error)
    }

    fn control_in(&mut self, request: u8, value: u16, buffer: &mut [u8]) -> Result<usize, UsbError> {
        let ([v0, v1], [n0, n1]) = (value.to_le_bytes(), (buffer.len() as u16).to_le_bytes());
        let data = self.0.lock().unwrap().control([0xA1, request, v0, v1, 0, 0, n0, n1], &[]).map_err(usb_error)?;
        buffer[..data.len()].copy_from_slice(&data);
        Ok(data.len())
    }
}

/// Atmel's bootloader, which cannot be part of this repository. It comes with
/// QMK, which is expected in the folder next to this one.
pub fn with_bootloader() -> Option<Avr> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../qmk_firmware/util/bootloader_atmega32u4_1_0_0.hex");
    let Ok(hex) = std::fs::read_to_string(&path) else {
        eprintln!("SKIPPED: {} is not there", path.display());
        return None;
    };
    let mut avr = Avr::new();
    let mut base = 0;
    for line in hex.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let bytes: Vec<u8> = (1..line.len()).step_by(2).map(|i| u8::from_str_radix(&line[i..i + 2], 16).unwrap()).collect();
        let (at, data) = (u16::from_be_bytes([bytes[1], bytes[2]]) as usize, &bytes[4..bytes.len() - 1]);
        match bytes[3] {
            0 => avr.flash[base + at..][..data.len()].copy_from_slice(data),
            2 => base = (u16::from_be_bytes([data[0], data[1]]) as usize) << 4,
            _ => {}
        }
    }
    Some(avr)
}
