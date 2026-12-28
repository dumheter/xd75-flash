//! The flashing procedure, which runs on its own thread while the window shows
//! how far it is.

use crate::dfu::{Bootloader, Transport};
use crate::firmware;
use crate::layout::Flash;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Whether a USB device is there and can be opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Presence {
    Absent,
    /// It has no driver, or the named one that we cannot use.
    NeedsDriver(Option<String>),
    /// It has the ID we look for, but its driver says that it is something else.
    OtherDevice(String),
    Ready,
}

/// Access to USB. Tests have their own.
pub trait Backend: Send {
    fn look(&mut self, vendor: u16, product: u16) -> Result<Presence, String>;
    fn open(&mut self, vendor: u16, product: u16) -> Result<Box<dyn Transport>, String>;
    fn install_driver(&mut self, vendor: u16, product: u16) -> Result<(), String>;
}

pub struct Job {
    pub image: Vec<u8>,
    pub flash: Flash,
    /// Where the old firmware is saved.
    pub backup: Option<PathBuf>,
    /// USB ID that the keyboard will have afterwards, if known.
    pub expect: Option<(u16, u16)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step {
    Connect,
    Backup,
    Erase,
    Write,
    Verify,
    Restart,
}

impl Step {
    pub const ALL: [Self; 6] = [Self::Connect, Self::Backup, Self::Erase, Self::Write, Self::Verify, Self::Restart];

    pub fn name(self) -> &'static str {
        match self {
            Self::Connect => "Connect",
            Self::Backup => "Save the old firmware",
            Self::Erase => "Erase",
            Self::Write => "Write",
            Self::Verify => "Verify",
            Self::Restart => "Restart the keyboard",
        }
    }

    pub fn applies_to(self, flash: &Flash) -> bool {
        match self {
            Self::Backup => flash.backup,
            Self::Verify => flash.verify,
            Self::Restart => flash.restart,
            _ => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum State {
    /// Waiting for the user to put the keyboard in flash mode.
    Waiting,
    /// Waiting for the user to agree to installing the driver.
    AskDriver { current: Option<String> },
    InstallingDriver,
    /// Part of the current step that is done, from 0 to 1.
    Working(Step, f32),
    Done,
    /// `erased`: the keyboard has no working firmware now.
    Failed { message: String, erased: bool },
    Cancelled,
}

impl State {
    pub fn is_final(&self) -> bool {
        matches!(self, Self::Done | Self::Failed { .. } | Self::Cancelled)
    }
}

#[derive(Debug, Clone)]
pub struct Status {
    pub state: State,
    /// Things worth knowing afterwards.
    pub notes: Vec<String>,
}

enum Command {
    InstallDriver,
    Cancel,
}

/// Handle to a running flash job.
pub struct Flasher {
    status: Arc<Mutex<Status>>,
    commands: Sender<Command>,
    pub flash: Flash,
}

impl Flasher {
    /// `wake` is called whenever the status changes.
    pub fn start(job: Job, backend: Box<dyn Backend>, wake: impl Fn() + Send + 'static) -> Self {
        let status = Arc::new(Mutex::new(Status { state: State::Waiting, notes: Vec::new() }));
        let (commands, receiver) = mpsc::channel();
        let flash = job.flash.clone();
        let mut worker = Worker { job, backend, status: Arc::clone(&status), commands: receiver, wake: Box::new(wake), erased: false };
        std::thread::spawn(move || {
            let end = match worker.run() {
                Ok(()) => State::Done,
                Err(Stop::Cancelled) => State::Cancelled,
                Err(Stop::Failed(message)) => State::Failed { message, erased: worker.erased },
            };
            worker.set(end);
        });
        Self { status, commands, flash }
    }

    pub fn status(&self) -> Status {
        self.status.lock().unwrap().clone()
    }

    pub fn install_driver(&self) {
        let _ = self.commands.send(Command::InstallDriver);
    }

    /// Stops while still waiting for the keyboard. Later it has no effect, as
    /// half-written firmware helps nobody.
    pub fn cancel(&self) {
        let _ = self.commands.send(Command::Cancel);
    }
}

enum Stop {
    Cancelled,
    Failed(String),
}

impl From<String> for Stop {
    fn from(message: String) -> Self {
        Self::Failed(message)
    }
}

struct Worker {
    job: Job,
    backend: Box<dyn Backend>,
    status: Arc<Mutex<Status>>,
    commands: Receiver<Command>,
    wake: Box<dyn Fn() + Send>,
    erased: bool,
}

const POLL: Duration = Duration::from_millis(250);

impl Worker {
    fn set(&self, state: State) {
        let mut status = self.status.lock().unwrap();
        if status.state != state {
            status.state = state;
            drop(status);
            (self.wake)();
        }
    }

    fn progress(&self, step: Step) -> impl FnMut(f32) {
        move |part| self.set(State::Working(step, part))
    }

    fn note(&self, text: impl Into<String>) {
        self.status.lock().unwrap().notes.push(text.into());
    }

    fn run(&mut self) -> Result<(), Stop> {
        firmware::check_image(&self.job.image)?;
        self.wait_for_keyboard()?;

        self.set(State::Working(Step::Connect, 0.0));
        let (vendor, product) = (self.job.flash.bootloader_vendor_id, self.job.flash.bootloader_product_id);
        let mut usb = self.open(vendor, product)?;
        let mut boot = Bootloader::new(&mut *usb)?;
        boot.identify()?;

        if self.job.flash.backup
            && let Some(path) = &self.job.backup
        {
            self.set(State::Working(Step::Backup, 0.0));
            // Atmel's bootloader does not allow this, but QMK's own does.
            match boot.read(firmware::APP_SIZE, self.progress(Step::Backup)) {
                Ok(old) if old.iter().all(|b| *b == 0xFF) => self.note("There was no old firmware to save"),
                Ok(old) => {
                    if let Some(dir) = path.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    std::fs::write(path, firmware::to_hex(&old)).map_err(|e| format!("Could not save the old firmware to {}: {e}. Nothing was changed on the keyboard", path.display()))?;
                    self.note(format!("Saved the old firmware as {}", path.display()));
                }
                Err(e) => {
                    self.note(format!("The old firmware was not saved. {e}"));
                    boot = Bootloader::new(&mut *usb)?;
                }
            }
        }

        let mut image = self.job.image.clone();
        image.truncate(image.iter().rposition(|b| *b != 0xFF).map_or(0, |i| i + 1).next_multiple_of(2).min(image.len()));
        self.set(State::Working(Step::Erase, 0.0));
        self.erased = true;
        boot.erase()?;
        boot.write(&image, self.progress(Step::Write))?;
        if self.job.flash.verify {
            let written = boot.read(image.len(), self.progress(Step::Verify))?;
            if let Some(at) = written.iter().zip(&image).position(|(a, b)| a != b) {
                return Err(Stop::Failed(format!("The keyboard's memory differs from what was written, starting at 0x{at:04X}")));
            }
        }
        self.erased = false;

        if self.job.flash.restart {
            self.set(State::Working(Step::Restart, 0.0));
            boot.launch()?;
            drop(usb);
            self.wait_for_restart(vendor, product);
        }
        Ok(())
    }

    fn wait_for_keyboard(&mut self) -> Result<(), Stop> {
        let (vendor, product) = (self.job.flash.bootloader_vendor_id, self.job.flash.bootloader_product_id);
        loop {
            match self.backend.look(vendor, product)? {
                Presence::Ready => return Ok(()),
                Presence::Absent => self.set(State::Waiting),
                Presence::NeedsDriver(current) => self.set(State::AskDriver { current }),
                Presence::OtherDevice(driver) => {
                    return Err(Stop::Failed(format!(
                        "The device with USB ID {vendor:04X}:{product:04X} is not a keyboard in flash mode: it uses the driver \"{driver}\". Check the bootloader ID in the USB tab"
                    )));
                }
            }
            match self.commands.recv_timeout(POLL) {
                Ok(Command::Cancel) | Err(mpsc::RecvTimeoutError::Disconnected) => return Err(Stop::Cancelled),
                Ok(Command::InstallDriver) => {
                    self.set(State::InstallingDriver);
                    self.backend.install_driver(vendor, product)?;
                    self.note("Installed the WinUSB driver for flash mode");
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
    }

    /// Windows needs a moment before a new device can be opened.
    fn open(&mut self, vendor: u16, product: u16) -> Result<Box<dyn Transport>, String> {
        let start = Instant::now();
        loop {
            match self.backend.open(vendor, product) {
                Err(_) if start.elapsed() < Duration::from_secs(5) => std::thread::sleep(POLL),
                result => return result,
            }
        }
    }

    fn wait_for_restart(&mut self, vendor: u16, product: u16) {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(8) {
            std::thread::sleep(POLL);
            let in_flash_mode = !matches!(self.backend.look(vendor, product), Ok(Presence::Absent));
            let started = match self.job.expect {
                Some((v, p)) => !matches!(self.backend.look(v, p), Ok(Presence::Absent)),
                None => true,
            };
            if !in_flash_mode && started {
                if self.job.expect.is_some() {
                    self.note("The keyboard started, and Windows sees it");
                }
                return;
            }
        }
        self.note("The firmware was written, but Windows does not see the keyboard yet. Unplug it and plug it in again");
    }
}
