//! An ATmega32U4 that is complete enough to run the XD75 firmware and Atmel's
//! USB bootloader: the CPU, timers, watchdog, EEPROM, self-programming, USB
//! device controller, key matrix and WS2812 LEDs. The test is the USB host.
#![allow(dead_code)]

use std::collections::VecDeque;

pub const CLOCK: u64 = 16_000_000;
pub const MS: u64 = CLOCK / 1000;
const PAGE: usize = 128;

// Data space addresses of the registers that do something here.
const PINB: usize = 0x23;
const PORTF: usize = 0x31;
const DDRF: usize = 0x30;
const TIFR0: usize = 0x35;
const TIFR3: usize = 0x38;
const EECR: usize = 0x3F;
const EEDR: usize = 0x40;
const EEARL: usize = 0x41;
const TCCR0B: usize = 0x45;
const TCNT0: usize = 0x46;
const OCR0A: usize = 0x47;
const PLLCSR: usize = 0x49;
const MCUSR: usize = 0x54;
const MCUCR: usize = 0x55;
const SPMCSR: usize = 0x57;
const SPL: usize = 0x5D;
const SREG: usize = 0x5F;
const WDTCSR: usize = 0x60;
const TIMSK0: usize = 0x6E;
const TIMSK3: usize = 0x71;
const TCCR3B: usize = 0x91;
const OCR3AL: usize = 0x98;
const USBCON: usize = 0xD8;
const USBSTA: usize = 0xD9;
const USBINT: usize = 0xDA;
const UDCON: usize = 0xE0;
const UDINT: usize = 0xE1;
const UDIEN: usize = 0xE2;
const UDFNUML: usize = 0xE4;
const UEINTX: usize = 0xE8;
const UENUM: usize = 0xE9;
const UERST: usize = 0xEA;
const UECONX: usize = 0xEB;
const UECFG0X: usize = 0xEC;
const UECFG1X: usize = 0xED;
const UESTA0X: usize = 0xEE;
const UESTA1X: usize = 0xEF;
const UEIENX: usize = 0xF0;
const UEDATX: usize = 0xF1;
const UEBCLX: usize = 0xF2;
const UEBCHX: usize = 0xF3;
const UEINT: usize = 0xF4;

const TXINI: u8 = 1 << 0;
const RXOUTI: u8 = 1 << 2;
const RXSTPI: u8 = 1 << 3;
const NAKOUTI: u8 = 1 << 4;
const RWAL: u8 = 1 << 5;
const FIFOCON: u8 = 1 << 7;
const STALLRQ: u8 = 1 << 5;

const C: u8 = 0;
const Z: u8 = 1;
const N: u8 = 2;
const V: u8 = 3;
const S: u8 = 4;
const H: u8 = 5;
const T: u8 = 6;
const I: u8 = 7;

#[derive(Default, Clone)]
struct Endpoint {
    flags: u8,
    control: u8,
    config0: u8,
    config1: u8,
    enabled_interrupts: u8,
    received: VecDeque<u8>,
    sending: Vec<u8>,
    sent: VecDeque<Vec<u8>>,
}

impl Endpoint {
    fn is_in(&self) -> bool {
        self.config0 & 1 != 0
    }
    fn banks(&self) -> usize {
        if self.config1 >> 2 & 3 == 0 { 1 } else { 2 }
    }
    fn size(&self) -> usize {
        8 << (self.config1 >> 4 & 7)
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum UsbFault {
    Stall,
    Timeout,
}

pub struct Avr {
    pub flash: Vec<u8>,
    pub eeprom: Vec<u8>,
    data: Vec<u8>,
    pc: usize,
    pub cycles: u64,
    interrupt_delay: bool,
    sleeping: bool,
    page_buffer: [u8; PAGE],
    timer0_start: u64,
    timer0_next: u64,
    timer3_next: u64,
    watchdog_start: u64,
    next_frame: u64,
    frame: u16,
    endpoints: [Endpoint; 7],
    pub bus_attached: bool,
    pub resets: u32,
    /// Keys that are down, as (row, column).
    pub pressed: Vec<(usize, usize)>,
    led_rise: u64,
    led_fall: u64,
    led_bits: Vec<bool>,
    /// The last complete frame sent to the RGB LEDs, as [r, g, b].
    pub leds: Vec<[u8; 3]>,
}

/// Port letter index (B = 0) and bit.
const ROW_PINS: [(usize, u8); 5] = [(2, 0), (2, 1), (2, 2), (2, 3), (2, 5)];
const COL_PINS: [(usize, u8); 15] = [
    (4, 0), (4, 1), (3, 6), (1, 7), (1, 6), (0, 6), (2, 4), (0, 1), (0, 7), (0, 5), (0, 4), (2, 7), (2, 6), (0, 3), (0, 0),
];

impl Avr {
    pub fn new() -> Self {
        let mut this = Self {
            flash: vec![0xFF; 0x8000],
            eeprom: vec![0xFF; 1024],
            data: vec![0; 0xB00],
            pc: 0,
            cycles: 0,
            interrupt_delay: false,
            sleeping: false,
            page_buffer: [0xFF; PAGE],
            timer0_start: 0,
            timer0_next: 0,
            timer3_next: 0,
            watchdog_start: 0,
            next_frame: MS,
            frame: 0,
            endpoints: Default::default(),
            bus_attached: true,
            resets: 0,
            pressed: Vec::new(),
            led_rise: 0,
            led_fall: 0,
            led_bits: Vec::new(),
            leds: Vec::new(),
        };
        this.data[MCUSR] = 1; // power-on
        this
    }

    pub fn pc(&self) -> usize {
        self.pc
    }

    pub fn load(&mut self, image: &[u8]) {
        self.flash[..image.len()].copy_from_slice(image);
    }

    /// Starts at the bootloader, as the reset button does.
    pub fn press_reset_button(&mut self) {
        self.reset(2);
        self.pc = 0x7000 / 2;
    }

    fn reset(&mut self, cause: u8) {
        // The memory keeps its contents, the registers do not.
        self.data[..0x100].fill(0);
        self.data[MCUSR] = cause;
        self.pc = 0;
        self.interrupt_delay = false;
        self.sleeping = false;
        self.endpoints = Default::default();
        self.timer0_next = 0;
        self.timer3_next = 0;
        self.resets += 1;
    }

    pub fn in_bootloader(&self) -> bool {
        self.pc >= 0x7000 / 2
    }

    /// Whether the device has its USB pull-up on.
    pub fn is_attached(&self) -> bool {
        self.data[USBCON] & 0x80 != 0 && self.data[UDCON] & 1 == 0
    }

    pub fn port_f_output(&self, bit: u8) -> bool {
        self.data[DDRF] >> bit & 1 != 0 && self.data[PORTF] >> bit & 1 != 0
    }

    pub fn port_b_output(&self, bit: u8) -> bool {
        self.data[0x24] >> bit & 1 != 0 && self.data[0x25] >> bit & 1 != 0
    }

    pub fn run(&mut self, cycles: u64) {
        let end = self.cycles + cycles;
        while self.cycles < end {
            self.step();
        }
    }

    pub fn run_ms(&mut self, ms: u64) {
        self.run(ms * MS);
    }

    /// Runs until the condition holds. Returns whether it did in time.
    pub fn run_until(&mut self, ms: u64, mut condition: impl FnMut(&mut Self) -> bool) -> bool {
        let end = self.cycles + ms * MS;
        while self.cycles < end {
            if condition(self) {
                return true;
            }
            self.step();
        }
        condition(self)
    }

    // ---- USB host ---------------------------------------------------------

    pub fn bus_reset(&mut self) {
        self.data[UDINT] |= 1 << 3;
        self.run_ms(10);
        self.data[UDINT] |= 1 << 4; // traffic after the reset
        self.run_ms(5);
    }

    pub fn suspend_bus(&mut self) {
        self.bus_attached = false;
        self.data[UDINT] |= 1 << 0;
    }

    pub fn resume_bus(&mut self) {
        self.bus_attached = true;
        // LUFA never clears the suspend flag, so the chip must do it.
        self.data[UDINT] &= !1;
        self.data[UDINT] |= 1 << 4;
    }

    /// One control transfer. `data` goes out, or up to `length` bytes come in.
    pub fn control(&mut self, setup: [u8; 8], data: &[u8]) -> Result<Vec<u8>, UsbFault> {
        const LIMIT: u64 = 5000;
        let length = u16::from_le_bytes([setup[6], setup[7]]) as usize;
        // A host never starts within microseconds of the last transfer.
        self.run(MS / 5);
        let ep = &mut self.endpoints[0];
        let size = ep.size();
        ep.received = setup.into();
        ep.sending.clear();
        ep.sent.clear();
        ep.control &= !STALLRQ;
        ep.flags = RXSTPI | TXINI;
        let wait = |this: &mut Self, done: fn(&Endpoint) -> bool| {
            if !this.run_until(LIMIT, |a| done(&a.endpoints[0]) || a.endpoints[0].control & STALLRQ != 0) {
                Err(UsbFault::Timeout)
            } else if this.endpoints[0].control & STALLRQ != 0 {
                Err(UsbFault::Stall)
            } else {
                Ok(())
            }
        };
        wait(self, |e| e.flags & RXSTPI == 0)?;
        if setup[0] & 0x80 != 0 {
            let mut input = Vec::new();
            loop {
                wait(self, |e| !e.sent.is_empty())?;
                let ep = &mut self.endpoints[0];
                let packet = ep.sent.pop_front().unwrap();
                ep.flags |= TXINI;
                let short = packet.len() < size;
                input.extend(packet);
                if short || input.len() >= length {
                    break;
                }
            }
            // The status stage drops what the device still wanted to send.
            self.endpoints[0].received.clear();
            self.endpoints[0].flags |= RXOUTI | NAKOUTI;
            let done = self.run_until(LIMIT, |a| {
                let ep = &mut a.endpoints[0];
                ep.sent.clear();
                ep.flags |= TXINI;
                ep.flags & RXOUTI == 0
            });
            if done { Ok(input) } else { Err(UsbFault::Timeout) }
        } else {
            for packet in data.chunks(size) {
                let ep = &mut self.endpoints[0];
                ep.received = packet.iter().copied().collect();
                ep.flags |= RXOUTI;
                wait(self, |e| e.flags & RXOUTI == 0)?;
            }
            wait(self, |e| !e.sent.is_empty())?;
            self.endpoints[0].sent.clear();
            self.endpoints[0].flags |= TXINI;
            Ok(Vec::new())
        }
    }

    pub fn descriptor(&mut self, kind: u8, index: u8, language: u16, length: u16) -> Result<Vec<u8>, UsbFault> {
        let [l0, l1] = language.to_le_bytes();
        let [n0, n1] = length.to_le_bytes();
        self.control([0x80, 6, index, kind, l0, l1, n0, n1], &[])
    }

    /// What Windows does with a new device, up to and including configuring it.
    pub fn enumerate(&mut self) -> Result<(), UsbFault> {
        if !self.run_until(3000, |a| a.is_attached()) {
            return Err(UsbFault::Timeout);
        }
        self.run_ms(20);
        self.bus_reset();
        self.descriptor(1, 0, 0, 64)?;
        self.bus_reset();
        self.control([0, 5, 9, 0, 0, 0, 0, 0], &[])?;
        self.run_ms(5);
        self.descriptor(1, 0, 0, 18)?;
        self.control([0, 9, 1, 0, 0, 0, 0, 0], &[])?;
        Ok(())
    }

    /// Takes the next packet that the device has ready on an endpoint.
    pub fn interrupt_in(&mut self, endpoint: usize) -> Option<Vec<u8>> {
        let ep = &mut self.endpoints[endpoint];
        let packet = ep.sent.pop_front()?;
        ep.flags |= TXINI | FIFOCON | RWAL;
        Some(packet)
    }

    // ---- registers --------------------------------------------------------

    fn selected(&mut self) -> &mut Endpoint {
        &mut self.endpoints[(self.data[UENUM] & 7).min(6) as usize]
    }

    fn pin(&self, port: usize) -> u8 {
        let (ddr, out) = (self.data[PINB + 3 * port + 1], self.data[PINB + 3 * port + 2]);
        let mut value = 0xFF & !ddr | out & ddr;
        for &(row, col) in &self.pressed {
            let ((rp, rb), (cp, cb)) = (ROW_PINS[row], COL_PINS[col]);
            if cp != port {
                continue;
            }
            let (row_ddr, row_out) = (self.data[PINB + 3 * rp + 1], self.data[PINB + 3 * rp + 2]);
            if row_ddr >> rb & 1 != 0 && row_out >> rb & 1 == 0 && ddr >> cb & 1 == 0 {
                value &= !(1 << cb);
            }
        }
        value
    }

    fn prescale(bits: u8) -> u64 {
        [0, 1, 8, 64, 256, 1024, 0, 0][(bits & 7) as usize]
    }

    fn read(&mut self, address: usize) -> u8 {
        match address {
            0x23 | 0x26 | 0x29 | 0x2C | 0x2F => self.pin((address - PINB) / 3),
            PLLCSR => self.data[PLLCSR] | self.data[PLLCSR] >> 1 & 1,
            TCNT0 => {
                let scale = Self::prescale(self.data[TCCR0B]);
                let ticks = (self.cycles - self.timer0_start).checked_div(scale).unwrap_or(0);
                (ticks % (self.data[OCR0A] as u64 + 1)) as u8
            }
            USBSTA => 1, // VBUS present
            UDFNUML => self.frame as u8,
            0xE5 => (self.frame >> 8) as u8 & 7,
            UEINTX => self.selected().flags,
            UECONX => self.selected().control,
            UECFG0X => self.selected().config0,
            UECFG1X => self.selected().config1,
            UESTA0X => {
                let ep = self.selected();
                let busy = if ep.is_in() { ep.sent.len() } else { 0 };
                (ep.config1 >> 1 & 1) << 7 | busy.min(3) as u8
            }
            UESTA1X => 0,
            UEIENX => self.selected().enabled_interrupts,
            UEDATX => self.selected().received.pop_front().unwrap_or(0),
            UEBCLX => {
                let ep = self.selected();
                if ep.flags & (RXSTPI | RXOUTI) != 0 { ep.received.len() as u8 } else { ep.sending.len() as u8 }
            }
            UEBCHX => 0,
            UEINT => self.endpoints.iter().enumerate().fold(0, |all, (i, e)| all | ((e.flags & e.enabled_interrupts & 0x5F != 0) as u8) << i),
            _ => self.data.get(address).copied().unwrap_or(0),
        }
    }

    fn write(&mut self, address: usize, value: u8) {
        match address {
            // Writing a one to an input register flips the output.
            0x23 | 0x26 | 0x29 | 0x2C | 0x2F => self.write(address + 2, self.data[address + 2] ^ value),
            PORTF => {
                self.led_pin(self.data[PORTF] >> 6 & 1 != 0, value >> 6 & 1 != 0);
                self.data[PORTF] = value;
            }
            TIFR0 | TIFR3 => self.data[address] &= !value,
            TCCR0B => {
                self.data[TCCR0B] = value;
                self.timer0_start = self.cycles;
                self.timer0_next = 0;
            }
            TCCR3B => {
                self.data[TCCR3B] = value;
                self.timer3_next = 0;
            }
            EECR => {
                let at = u16::from_le_bytes([self.data[EEARL], self.data[EEARL + 1]]) as usize & 0x3FF;
                if value & 1 != 0 {
                    self.data[EEDR] = self.eeprom[at];
                }
                if value & 2 != 0 && self.data[EECR] & 4 != 0 {
                    self.eeprom[at] = self.data[EEDR];
                }
                self.data[EECR] = value & !3;
            }
            WDTCSR => {
                self.data[WDTCSR] = value & 0x7F & !0x10;
                self.watchdog_start = self.cycles;
            }
            UDINT | USBINT => self.data[address] &= value,
            USBCON => {
                // The chip notices the bus power once its USB pads are on.
                if value & !self.data[USBCON] & 0x10 != 0 {
                    self.data[USBINT] |= 1;
                }
                self.data[USBCON] = value;
            }
            UEINTX => self.write_endpoint_flags(value),
            UERST => {
                for i in 0..7 {
                    if value >> i & 1 != 0 {
                        self.endpoints[i].received.clear();
                        self.endpoints[i].sending.clear();
                        self.endpoints[i].sent.clear();
                    }
                }
                self.data[UERST] = value;
            }
            UECONX => {
                let ep = self.selected();
                let stall = (ep.control | value) & STALLRQ & if value & 0x10 != 0 { 0 } else { 0xFF };
                ep.control = value & 1 | stall;
            }
            UECFG0X => self.selected().config0 = value,
            UECFG1X => {
                let ep = self.selected();
                ep.config1 = value;
                if value & 2 != 0 {
                    ep.flags = if ep.config0 >> 6 == 0 {
                        TXINI
                    } else if ep.is_in() {
                        TXINI | FIFOCON | RWAL
                    } else {
                        0
                    };
                }
            }
            UEIENX => self.selected().enabled_interrupts = value,
            UEDATX => {
                let ep = self.selected();
                if ep.sending.len() < ep.size() {
                    ep.sending.push(value);
                }
                if ep.sending.len() == ep.size() {
                    ep.flags &= !RWAL;
                }
            }
            _ => {
                if let Some(byte) = self.data.get_mut(address) {
                    *byte = value;
                }
            }
        }
    }

    /// Writing a zero clears a flag, and hands the buffer to the other side.
    fn write_endpoint_flags(&mut self, value: u8) {
        let ep = self.selected();
        let cleared = ep.flags & !value;
        ep.flags &= value;
        if ep.config0 >> 6 == 0 {
            if cleared & (RXSTPI | RXOUTI) != 0 {
                ep.received.clear();
            }
            if cleared & TXINI != 0 {
                let packet = std::mem::take(&mut ep.sending);
                ep.sent.push_back(packet);
            }
        } else if ep.is_in() && cleared & FIFOCON != 0 {
            let packet = std::mem::take(&mut ep.sending);
            ep.sent.push_back(packet);
            ep.flags &= !(RWAL | TXINI);
            if ep.sent.len() < ep.banks() {
                ep.flags |= TXINI | FIFOCON | RWAL;
            }
        }
    }

    /// Decodes the WS2812 signal: a long pulse is a one, a short one is a zero.
    fn led_pin(&mut self, before: bool, after: bool) {
        if !before && after {
            if self.cycles - self.led_fall > CLOCK / 100_000 {
                self.led_bits.clear();
            }
            self.led_rise = self.cycles;
        } else if before && !after {
            self.led_bits.push(self.cycles - self.led_rise > 9);
            self.led_fall = self.cycles;
            if self.led_bits.len() == 6 * 24 {
                let bytes: Vec<u8> = self.led_bits.chunks(8).map(|b| b.iter().fold(0, |v, bit| v << 1 | *bit as u8)).collect();
                self.leds = bytes.chunks(3).map(|c| [c[1], c[0], c[2]]).collect();
            }
        }
    }

    // ---- peripherals and interrupts ---------------------------------------

    fn tick(&mut self) {
        let scale = Self::prescale(self.data[TCCR0B]);
        if scale > 0 {
            let period = scale * (self.data[OCR0A] as u64 + 1);
            if self.timer0_next == 0 {
                self.timer0_next = self.cycles + period;
            } else if self.cycles >= self.timer0_next {
                self.timer0_next += period;
                self.data[TIFR0] |= 2;
            }
        }
        let scale = Self::prescale(self.data[TCCR3B]);
        if scale > 0 {
            let period = scale * (u16::from_le_bytes([self.data[OCR3AL], self.data[OCR3AL + 1]]) as u64 + 1);
            if self.timer3_next == 0 {
                self.timer3_next = self.cycles + period;
            } else if self.cycles >= self.timer3_next {
                self.timer3_next = self.cycles.max(self.timer3_next + period);
                self.data[TIFR3] |= 2;
            }
        }
        if self.cycles >= self.next_frame {
            self.next_frame += MS;
            if self.bus_attached {
                self.frame = self.frame + 1 & 0x7FF;
                self.data[UDINT] |= 1 << 2;
            }
        }
        let watchdog = self.data[WDTCSR];
        if watchdog & 0x48 != 0 {
            let stage = watchdog >> 2 & 8 | watchdog & 7;
            if self.cycles - self.watchdog_start > 256_000 << stage {
                self.watchdog_start = self.cycles;
                if watchdog & 0x40 != 0 {
                    self.data[WDTCSR] |= 0x80;
                } else {
                    self.reset(8);
                }
            }
        }
    }

    fn pending_interrupt(&mut self) -> Option<usize> {
        if self.data[UDINT] & self.data[UDIEN] != 0 || self.data[USBINT] & self.data[USBCON] & 1 != 0 {
            return Some(10);
        }
        if self.endpoints.iter().any(|e| e.flags & e.enabled_interrupts & 0x5F != 0) {
            return Some(11);
        }
        if self.data[WDTCSR] & 0xC0 == 0xC0 {
            self.data[WDTCSR] &= !0xC0;
            return Some(12);
        }
        for (flag, mask, vector) in [(TIFR0, TIMSK0, 21), (TIFR3, TIMSK3, 32)] {
            if self.data[flag] & self.data[mask] & 2 != 0 {
                self.data[flag] &= !2;
                return Some(vector);
            }
        }
        None
    }

    fn step(&mut self) {
        self.tick();
        if self.data[SREG] >> I & 1 != 0 && !self.interrupt_delay {
            if let Some(vector) = self.pending_interrupt() {
                self.sleeping = false;
                self.push_pc(self.pc);
                self.set_flag(I, false);
                let base = if self.data[MCUCR] & 2 != 0 { 0x7000 / 2 } else { 0 };
                self.pc = base + vector * 2;
                self.cycles += 5;
            }
        }
        self.interrupt_delay = false;
        if self.sleeping {
            self.cycles += 16;
            return;
        }
        self.execute();
    }

    // ---- CPU --------------------------------------------------------------

    fn fetch(&mut self) -> u16 {
        let at = self.pc * 2 & 0x7FFF;
        self.pc = self.pc + 1 & 0x3FFF;
        u16::from_le_bytes([self.flash[at], self.flash[at + 1]])
    }

    fn flag(&self, bit: u8) -> bool {
        self.data[SREG] >> bit & 1 != 0
    }

    fn set_flag(&mut self, bit: u8, on: bool) {
        self.data[SREG] = self.data[SREG] & !(1 << bit) | (on as u8) << bit;
    }

    fn pair(&self, low: usize) -> u16 {
        u16::from_le_bytes([self.data[low], self.data[low + 1]])
    }

    fn set_pair(&mut self, low: usize, value: u16) {
        self.data[low..low + 2].copy_from_slice(&value.to_le_bytes());
    }

    fn push(&mut self, value: u8) {
        let sp = self.pair(SPL);
        self.write(sp as usize, value);
        self.set_pair(SPL, sp.wrapping_sub(1));
    }

    fn pop(&mut self) -> u8 {
        let sp = self.pair(SPL).wrapping_add(1);
        self.set_pair(SPL, sp);
        self.read(sp as usize)
    }

    fn push_pc(&mut self, pc: usize) {
        self.push(pc as u8);
        self.push((pc >> 8) as u8);
    }

    fn pop_pc(&mut self) -> usize {
        let high = self.pop() as usize;
        high << 8 | self.pop() as usize
    }

    fn sign_flags(&mut self, result: u8, overflow: bool) {
        let negative = result & 0x80 != 0;
        self.set_flag(N, negative);
        self.set_flag(V, overflow);
        self.set_flag(S, negative != overflow);
    }

    fn add(&mut self, a: u8, b: u8, carry: bool) -> u8 {
        let result = a.wrapping_add(b).wrapping_add(carry as u8);
        let carries = a & b | (a | b) & !result;
        self.set_flag(H, carries & 8 != 0);
        self.set_flag(C, carries & 0x80 != 0);
        self.set_flag(Z, result == 0);
        self.sign_flags(result, (a ^ result) & (b ^ result) & 0x80 != 0);
        result
    }

    /// `keep_zero` is how SBC, SBCI and CPC make multi-byte compares work.
    fn subtract(&mut self, a: u8, b: u8, carry: bool, keep_zero: bool) -> u8 {
        let result = a.wrapping_sub(b).wrapping_sub(carry as u8);
        let borrows = !a & b | (!a | b) & result;
        self.set_flag(H, borrows & 8 != 0);
        self.set_flag(C, borrows & 0x80 != 0);
        let zero = result == 0 && (!keep_zero || self.flag(Z));
        self.set_flag(Z, zero);
        self.sign_flags(result, (a ^ b) & (a ^ result) & 0x80 != 0);
        result
    }

    fn logic(&mut self, result: u8) -> u8 {
        self.set_flag(Z, result == 0);
        self.sign_flags(result, false);
        result
    }

    fn shifted_right(&mut self, before: u8, result: u8) -> u8 {
        let carry = before & 1 != 0;
        self.set_flag(C, carry);
        self.set_flag(Z, result == 0);
        self.sign_flags(result, (result & 0x80 != 0) != carry);
        result
    }

    fn skip(&mut self) {
        let next = self.fetch();
        let two_words = next & 0xFE0F == 0x9000 || next & 0xFE0F == 0x9200 || next & 0xFE0E == 0x940C || next & 0xFE0E == 0x940E;
        self.cycles += 1 + two_words as u64;
        if two_words {
            self.fetch();
        }
    }

    fn load_program(&mut self, address: u16) -> u8 {
        // With BLBSET or SIGRD set, LPM reads fuses and the signature instead.
        let mode = self.data[SPMCSR] & 0x29;
        self.data[SPMCSR] &= 0x80;
        match mode {
            0x09 => [0x5E, 0xFF, 0xF3, 0x99][(address & 3) as usize],
            0x21 => [0x1E, 0xFF, 0x95, 0xFF, 0x87][(address as usize).min(4)],
            _ => self.flash[address as usize & 0x7FFF],
        }
    }

    fn store_program(&mut self) {
        let z = self.pair(30) as usize;
        let page = z & 0x7FFF & !(PAGE - 1);
        match self.data[SPMCSR] & 0x3F {
            0x01 => {
                let at = z & (PAGE - 2);
                self.page_buffer[at] = self.data[0];
                self.page_buffer[at + 1] = self.data[1];
            }
            0x03 => {
                assert!(page < 0x7000, "the bootloader erased itself at {page:#x}");
                self.flash[page..page + PAGE].fill(0xFF);
                self.cycles += 4 * MS;
            }
            0x05 => {
                assert!(page < 0x7000, "the bootloader wrote over itself at {page:#x}");
                // Writing can only clear bits.
                for (cell, new) in self.flash[page..].iter_mut().zip(self.page_buffer) {
                    *cell &= new;
                }
                self.page_buffer.fill(0xFF);
                self.cycles += 4 * MS;
            }
            _ => {}
        }
        self.data[SPMCSR] &= 0x80;
    }

    fn execute(&mut self) {
        let op = self.fetch();
        self.cycles += 1;
        let d = (op >> 4 & 0x1F) as usize;
        let r = (op & 0x0F | op >> 5 & 0x10) as usize;
        let dh = 16 + (op >> 4 & 0x0F) as usize;
        let k = (op & 0x0F | op >> 4 & 0xF0) as u8;
        match op >> 12 {
            0x0 => match op >> 10 & 3 {
                0 => match op >> 8 & 3 {
                    0 => assert!(op == 0, "bad instruction {op:04X} at {:#x}", self.pc * 2 - 2),
                    1 => {
                        let from = (op & 0x0F) as usize * 2;
                        self.set_pair((op >> 4 & 0x0F) as usize * 2, self.pair(from));
                    }
                    2 => self.multiply(self.data[dh] as i8 as i32 * self.data[16 + (op & 0x0F) as usize] as i8 as i32, false),
                    _ => {
                        let (a, b) = (self.data[16 + (op >> 4 & 7) as usize], self.data[16 + (op & 7) as usize]);
                        match op >> 3 & 0x11 {
                            0x00 => self.multiply(a as i8 as i32 * b as i32, false),
                            0x01 => self.multiply(a as i32 * b as i32, true),
                            0x10 => self.multiply(a as i8 as i32 * b as i8 as i32, true),
                            _ => self.multiply(a as i8 as i32 * b as i32, true),
                        }
                    }
                },
                1 => {
                    self.subtract(self.data[d], self.data[r], self.flag(C), true);
                }
                2 => self.data[d] = self.subtract(self.data[d], self.data[r], self.flag(C), true),
                _ => self.data[d] = self.add(self.data[d], self.data[r], false),
            },
            0x1 => match op >> 10 & 3 {
                0 => {
                    if self.data[d] == self.data[r] {
                        self.skip();
                    }
                }
                1 => {
                    self.subtract(self.data[d], self.data[r], false, false);
                }
                2 => self.data[d] = self.subtract(self.data[d], self.data[r], false, false),
                _ => self.data[d] = self.add(self.data[d], self.data[r], self.flag(C)),
            },
            0x2 => {
                let (a, b) = (self.data[d], self.data[r]);
                self.data[d] = match op >> 10 & 3 {
                    0 => self.logic(a & b),
                    1 => self.logic(a ^ b),
                    2 => self.logic(a | b),
                    _ => b,
                };
            }
            0x3 => {
                self.subtract(self.data[dh], k, false, false);
            }
            0x4 => self.data[dh] = self.subtract(self.data[dh], k, self.flag(C), true),
            0x5 => self.data[dh] = self.subtract(self.data[dh], k, false, false),
            0x6 => self.data[dh] = self.logic(self.data[dh] | k),
            0x7 => self.data[dh] = self.logic(self.data[dh] & k),
            0x8 | 0xA => {
                let q = op & 7 | op >> 7 & 0x18 | op >> 8 & 0x20;
                let base = if op & 8 != 0 { 28 } else { 30 };
                let address = self.pair(base).wrapping_add(q) as usize;
                self.cycles += 1;
                if op & 0x200 != 0 {
                    self.write(address, self.data[d]);
                } else {
                    self.data[d] = self.read(address);
                }
            }
            0x9 => self.execute_9(op, d),
            0xB => {
                let io = 0x20 + (op & 0x0F | op >> 5 & 0x30) as usize;
                if op & 0x800 != 0 {
                    self.write(io, self.data[d]);
                } else {
                    self.data[d] = self.read(io);
                }
            }
            0xC | 0xD => {
                let offset = ((op << 4) as i16 >> 4) as isize;
                self.cycles += 1;
                if op >> 12 == 0xD {
                    self.push_pc(self.pc);
                    self.cycles += 1;
                }
                self.pc = (self.pc as isize + offset) as usize & 0x3FFF;
            }
            0xE => self.data[dh] = k,
            _ => {
                let bit = (op & 7) as u8;
                match op >> 9 & 7 {
                    n @ 0..=3 => {
                        // BRBS and BRBC
                        if self.flag(bit) == (n < 2) {
                            let offset = ((op << 6) as i16 >> 9) as isize;
                            self.pc = (self.pc as isize + offset) as usize & 0x3FFF;
                            self.cycles += 1;
                        }
                    }
                    4 => self.data[d] = self.data[d] & !(1 << bit) | (self.flag(T) as u8) << bit,
                    5 => self.set_flag(T, self.data[d] >> bit & 1 != 0),
                    n => {
                        if (self.data[d] >> bit & 1 != 0) == (n == 7) {
                            self.skip();
                        }
                    }
                }
            }
        }
    }

    fn multiply(&mut self, product: i32, fractional: bool) {
        self.cycles += 1;
        self.set_flag(C, product & 0x8000 != 0);
        let result = if fractional { product << 1 } else { product } as u16;
        self.set_flag(Z, result == 0);
        self.set_pair(0, result);
    }

    fn execute_9(&mut self, op: u16, d: usize) {
        match op >> 9 & 7 {
            0 | 1 => {
                let store = op & 0x200 != 0;
                self.cycles += 1;
                let (base, step): (usize, i8) = match op & 0x0F {
                    0x0 => {
                        let address = self.fetch() as usize;
                        if store {
                            self.write(address, self.data[d]);
                        } else {
                            self.data[d] = self.read(address);
                        }
                        return;
                    }
                    0x1 => (30, 1),
                    0x2 => (30, -1),
                    0x4 | 0x5 if !store => {
                        let z = self.pair(30);
                        self.data[d] = self.load_program(z);
                        self.cycles += 1;
                        if op & 1 != 0 {
                            self.set_pair(30, z.wrapping_add(1));
                        }
                        return;
                    }
                    0x9 => (28, 1),
                    0xA => (28, -1),
                    0xC => (26, 0),
                    0xD => (26, 1),
                    0xE => (26, -1),
                    0xF => {
                        if store {
                            self.push(self.data[d]);
                        } else {
                            self.data[d] = self.pop();
                        }
                        return;
                    }
                    _ => panic!("bad instruction {op:04X} at {:#x}", self.pc * 2 - 2),
                };
                let value = self.data[d];
                let mut pointer = self.pair(base);
                if step < 0 {
                    pointer = pointer.wrapping_sub(1);
                }
                if store {
                    self.write(pointer as usize, value);
                } else {
                    self.data[d] = self.read(pointer as usize);
                }
                if step > 0 {
                    pointer = pointer.wrapping_add(1);
                }
                if step != 0 {
                    self.set_pair(base, pointer);
                }
            }
            2 => self.execute_94(op, d),
            3 => {
                // ADIW and SBIW
                let low = 24 + (op >> 4 & 3) as usize * 2;
                let k = op & 0x0F | op >> 2 & 0x30;
                let before = self.pair(low);
                let subtract = op & 0x100 != 0;
                let after = if subtract { before.wrapping_sub(k) } else { before.wrapping_add(k) };
                self.set_pair(low, after);
                let (was, is) = (before & 0x8000 != 0, after & 0x8000 != 0);
                self.set_flag(C, if subtract { is && !was } else { !is && was });
                self.sign_flags((after >> 8) as u8, if subtract { was && !is } else { !was && is });
                self.set_flag(Z, after == 0);
                self.cycles += 1;
            }
            4 | 5 => {
                let io = 0x20 + (op >> 3 & 0x1F) as usize;
                let mask = 1 << (op & 7);
                match op >> 8 & 3 {
                    0 => {
                        let value = self.read_modify(io) & !mask;
                        self.write(io, value);
                        self.cycles += 1;
                    }
                    2 => {
                        // Input registers flip only the addressed bit.
                        let value = if matches!(io, 0x23 | 0x26 | 0x29 | 0x2C | 0x2F) { mask } else { self.read_modify(io) | mask };
                        self.write(io, value);
                        self.cycles += 1;
                    }
                    n => {
                        if (self.read(io) & mask != 0) == (n == 3) {
                            self.skip();
                        }
                    }
                }
            }
            _ => {
                let r = (op & 0x0F | op >> 5 & 0x10) as usize;
                self.multiply(self.data[d] as i32 * self.data[r] as i32, false);
            }
        }
    }

    fn read_modify(&mut self, io: usize) -> u8 {
        if matches!(io, 0x35..=0x3B) { 0 } else { self.read(io) }
    }

    fn execute_94(&mut self, op: u16, d: usize) {
        let value = self.data[d];
        match op & 0x0F {
            0x0 => {
                self.data[d] = self.logic(!value);
                self.set_flag(C, true);
            }
            0x1 => self.data[d] = self.subtract(0, value, false, false),
            0x2 => self.data[d] = value.rotate_left(4),
            0x3 => {
                let result = value.wrapping_add(1);
                self.set_flag(Z, result == 0);
                self.sign_flags(result, result == 0x80);
                self.data[d] = result;
            }
            0x5 => self.data[d] = self.shifted_right(value, value >> 1 | value & 0x80),
            0x6 => self.data[d] = self.shifted_right(value, value >> 1),
            0x7 => self.data[d] = self.shifted_right(value, value >> 1 | (self.flag(C) as u8) << 7),
            0xA => {
                let result = value.wrapping_sub(1);
                self.set_flag(Z, result == 0);
                self.sign_flags(result, result == 0x7F);
                self.data[d] = result;
            }
            0xC..=0xF => {
                let high = (op >> 3 & 0x3E | op & 1) as usize;
                let target = self.fetch() as usize | high << 16;
                self.cycles += 2;
                if op & 2 != 0 {
                    self.push_pc(self.pc);
                    self.cycles += 1;
                }
                self.pc = target & 0x3FFF;
            }
            0x8 => match op {
                0x9408..=0x94F8 if op & 0xFF0F == 0x9408 => {
                    self.set_flag((op >> 4 & 7) as u8, op & 0x80 == 0);
                    if op == 0x9478 {
                        self.interrupt_delay = true;
                    }
                }
                0x9508 => {
                    self.pc = self.pop_pc() & 0x3FFF;
                    self.cycles += 3;
                }
                0x9518 => {
                    self.pc = self.pop_pc() & 0x3FFF;
                    self.set_flag(I, true);
                    self.interrupt_delay = true;
                    self.cycles += 3;
                }
                0x9588 => self.sleeping = true,
                0x95A8 => self.watchdog_start = self.cycles,
                0x95C8 => {
                    let z = self.pair(30);
                    self.data[0] = self.load_program(z);
                    self.cycles += 2;
                }
                0x95E8 => self.store_program(),
                _ => panic!("bad instruction {op:04X} at {:#x}", self.pc * 2 - 2),
            },
            0x9 if op == 0x9409 || op == 0x9509 => {
                if op == 0x9509 {
                    self.push_pc(self.pc);
                    self.cycles += 1;
                }
                self.pc = self.pair(30) as usize & 0x3FFF;
                self.cycles += 1;
            }
            _ => panic!("bad instruction {op:04X} at {:#x}", self.pc * 2 - 2),
        }
    }
}
