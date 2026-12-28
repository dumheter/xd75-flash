//! The flashing procedure, against Atmel's real bootloader in the emulator and
//! against a bootloader that misbehaves.

mod bootloader;
mod emulator;

use bootloader::{Emulated, KEYBOARD, with_bootloader};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use xd75_flash::dfu::{Transport, UsbError};
use xd75_flash::firmware::{self, APP_SIZE};
use xd75_flash::flasher::{Backend, Flasher, Job, Presence, State, Step};
use xd75_flash::layout::Layout;

const DFU: (u16, u16) = (0x03EB, 0x2FF4);

fn wait_for(flasher: &Flasher, wanted: impl Fn(&State) -> bool) -> State {
    let start = Instant::now();
    loop {
        let state = flasher.status().state;
        if wanted(&state) || state.is_final() {
            return state;
        }
        assert!(start.elapsed() < Duration::from_secs(60), "stuck at {state:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn job(image: Vec<u8>) -> Job {
    Job { image, flash: Layout::new("test", "xd75").flash, backup: None, expect: Some(KEYBOARD) }
}

// ---- the real bootloader -----------------------------------------------------

#[test]
fn flashing_through_the_real_bootloader() {
    let Some(mut avr) = with_bootloader() else { return };
    // The keyboard has other firmware at first, filling all of the memory.
    let old: Vec<u8> = (0..APP_SIZE).map(|i| (i * 7 + i / 256) as u8).collect();
    avr.load(&old);
    let boot = avr.flash[APP_SIZE..].to_vec();
    avr.press_reset_button();
    let avr = Arc::new(Mutex::new(avr));

    let dir = std::env::temp_dir().join(format!("xd75-flash-test-{}", std::process::id()));
    let mut layout = Layout::dumheter("test");
    layout.usb.product = "Flashed".into();
    let image = firmware::build(&layout, 77).unwrap();
    let mut job = job(image.clone());
    (job.flash.backup, job.flash.verify, job.flash.restart) = (true, true, true);
    job.backup = Some(dir.join("old.hex"));
    let flasher = Flasher::start(job, Box::new(Emulated(Arc::clone(&avr))), || ());
    let end = wait_for(&flasher, |_| false);
    let notes = flasher.status().notes;
    assert_eq!(end, State::Done, "{notes:?}");
    // This bootloader does not let anyone read what is there before an erase.
    assert!(notes.iter().any(|n| n.contains("not saved") && n.contains("protected")), "{notes:?}");
    assert!(!dir.exists());
    assert!(notes.iter().any(|n| n.contains("The keyboard started")), "{notes:?}");

    let mut avr = avr.lock().unwrap();
    assert!(avr.flash[..image.len()] == image, "the memory differs");
    assert!(avr.flash[image.len()..APP_SIZE].iter().all(|b| *b == 0xFF));
    assert!(avr.flash[APP_SIZE..] == boot, "the bootloader changed");
    avr.enumerate().unwrap();
    let name = avr.descriptor(3, 2, 0x0409, 255).unwrap();
    assert_eq!(name[2..], "Flashed".encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>());
}

#[test]
fn flash_mode_key_leads_to_the_real_bootloader() {
    let Some(mut avr) = with_bootloader() else { return };
    avr.load(&firmware::build(&Layout::dumheter("test"), 1).unwrap());
    avr.enumerate().unwrap();
    avr.run_ms(1300);
    avr.pressed = vec![(4, 3)];
    avr.run_ms(30);
    avr.pressed.push((4, 10));
    assert!(avr.run_until(5000, |a| a.in_bootloader()));
    avr.pressed.clear();
    avr.enumerate().unwrap();
    assert_eq!(avr.descriptor(1, 0, 0, 18).unwrap()[8..12], [0xEB, 0x03, 0xF4, 0x2F]);
    avr.run_ms(1000);
    assert!(avr.in_bootloader(), "it stays there");
}

// ---- things that go wrong ------------------------------------------------------

#[derive(Default)]
struct Fake {
    absent: bool,
    driver: Option<Option<String>>,
    other: bool,
    install_error: Option<String>,
    signature: Option<[u8; 4]>,
    memory: Vec<u8>,
    protected: bool,
    lose_bit: bool,
    unplug_at: Option<usize>,
    slow_erase: u32,
    // How the conversation is going.
    status: u8,
    busy: u32,
    reply: Vec<u8>,
    writes: usize,
    installs: u32,
    launched: bool,
}

#[derive(Clone)]
struct Shared(Arc<Mutex<Fake>>);

impl Backend for Shared {
    fn look(&mut self, vendor: u16, product: u16) -> Result<Presence, String> {
        let fake = self.0.lock().unwrap();
        Ok(if (vendor, product) == KEYBOARD {
            if fake.launched { Presence::Ready } else { Presence::Absent }
        } else if fake.absent || fake.launched {
            Presence::Absent
        } else if fake.other {
            Presence::OtherDevice("usbstor".into())
        } else if let Some(driver) = &fake.driver {
            Presence::NeedsDriver(driver.clone())
        } else {
            Presence::Ready
        })
    }

    fn open(&mut self, _: u16, _: u16) -> Result<Box<dyn Transport>, String> {
        Ok(Box::new(self.clone()))
    }

    fn install_driver(&mut self, vendor: u16, product: u16) -> Result<(), String> {
        assert_eq!((vendor, product), DFU);
        let mut fake = self.0.lock().unwrap();
        fake.installs += 1;
        if let Some(e) = &fake.install_error {
            return Err(e.clone());
        }
        fake.driver = None;
        Ok(())
    }
}

impl Transport for Shared {
    fn control_out(&mut self, request: u8, _: u16, data: &[u8]) -> Result<(), UsbError> {
        let mut fake = self.0.lock().unwrap();
        let gone = || UsbError { stalled: false, message: "the device is gone".into() };
        if request != 1 {
            fake.status = 0;
            return Ok(());
        }
        match data {
            [] => fake.launched = true,
            [5, 1, index] => {
                let signature = fake.signature.unwrap_or([0x58, 0x1E, 0x95, 0x87]);
                fake.reply = vec![signature[[0x30, 0x31, 0x60, 0x61].iter().position(|i| i == index).unwrap()]];
            }
            [5, 0, 0] => fake.reply = vec![0x10],
            [6, 3, 0, 0] | [4, 3, 0] => {}
            [4, 0, 0xFF] => {
                fake.memory = vec![0xFF; APP_SIZE];
                fake.busy = fake.slow_erase;
            }
            [3, 0, a, b, c, d] => {
                let (from, to) = (u16::from_be_bytes([*a, *b]) as usize, u16::from_be_bytes([*c, *d]) as usize);
                fake.reply = fake.memory[from..=to].to_vec();
            }
            [1, 0, a, b, c, d, rest @ ..] => {
                fake.writes += 1;
                if fake.unplug_at == Some(fake.writes) {
                    return Err(gone());
                }
                let (from, to) = (u16::from_be_bytes([*a, *b]) as usize, u16::from_be_bytes([*c, *d]) as usize);
                assert_eq!(rest.len(), 26 + to + 1 - from + 16);
                fake.memory[from..=to].copy_from_slice(&rest[26..][..to + 1 - from]);
                if fake.lose_bit && fake.writes == 3 {
                    fake.memory[from + 5] ^= 4;
                }
            }
            other => panic!("unexpected command {other:02X?}"),
        }
        Ok(())
    }

    fn control_in(&mut self, request: u8, _: u16, buffer: &mut [u8]) -> Result<usize, UsbError> {
        let mut fake = self.0.lock().unwrap();
        if request == 3 {
            let busy = fake.busy > 0;
            fake.busy = fake.busy.saturating_sub(1);
            buffer.copy_from_slice(&if busy { [9, 0, 0, 0, 4, 0] } else { [fake.status, 0, 0, 0, if fake.status == 0 { 2 } else { 10 }, 0] });
            return Ok(6);
        }
        if fake.protected && buffer.len() > 1 {
            fake.status = 2;
            return Err(UsbError { stalled: true, message: "refused".into() });
        }
        buffer.copy_from_slice(&fake.reply);
        Ok(buffer.len())
    }
}

fn image() -> Vec<u8> {
    firmware::build(&Layout::new("test", "xd75"), 1).unwrap()
}

fn run(fake: Fake, change: impl FnOnce(&mut Job)) -> (State, Vec<String>, Arc<Mutex<Fake>>) {
    let fake = Arc::new(Mutex::new(Fake { memory: vec![0x11; APP_SIZE], ..fake }));
    let mut job = job(image());
    change(&mut job);
    let flasher = Flasher::start(job, Box::new(Shared(Arc::clone(&fake))), || ());
    let state = wait_for(&flasher, |_| false);
    (state, flasher.status().notes, fake)
}

fn message(state: State) -> (String, bool) {
    match state {
        State::Failed { message, erased } => (message, erased),
        other => panic!("{other:?}"),
    }
}

#[test]
fn slow_erase_is_fine() {
    let (state, notes, fake) = run(Fake { slow_erase: 5, ..Fake::default() }, |_| ());
    assert_eq!(state, State::Done, "{notes:?}");
    assert!(fake.lock().unwrap().memory.starts_with(&image()));
}

#[test]
fn options_are_followed() {
    let (state, notes, fake) = run(Fake { lose_bit: true, ..Fake::default() }, |job| {
        (job.flash.verify, job.flash.restart, job.flash.backup) = (false, false, false);
        job.backup = Some(PathBuf::from("Z:/never/written.hex"));
    });
    assert_eq!(state, State::Done, "{notes:?}");
    assert!(!fake.lock().unwrap().launched);
}

#[test]
fn waits_for_the_keyboard_and_can_be_cancelled() {
    let fake = Arc::new(Mutex::new(Fake { absent: true, memory: vec![0x11; APP_SIZE], ..Fake::default() }));
    let flasher = Flasher::start(job(image()), Box::new(Shared(Arc::clone(&fake))), || ());
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(flasher.status().state, State::Waiting);
    flasher.cancel();
    assert_eq!(wait_for(&flasher, |_| false), State::Cancelled);
    assert!(fake.lock().unwrap().memory.iter().all(|b| *b == 0x11));

    let flasher = Flasher::start(job(image()), Box::new(Shared(Arc::clone(&fake))), || ());
    fake.lock().unwrap().absent = false;
    assert_eq!(wait_for(&flasher, |_| false), State::Done);
}

#[test]
fn asks_before_installing_a_driver() {
    let fake = Arc::new(Mutex::new(Fake { driver: Some(Some("libusb0".into())), memory: vec![0x11; APP_SIZE], ..Fake::default() }));
    let flasher = Flasher::start(job(image()), Box::new(Shared(Arc::clone(&fake))), || ());
    let asked = wait_for(&flasher, |s| matches!(s, State::AskDriver { .. }));
    assert_eq!(asked, State::AskDriver { current: Some("libusb0".into()) });
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(fake.lock().unwrap().installs, 0);
    flasher.install_driver();
    assert_eq!(wait_for(&flasher, |_| false), State::Done);
    assert_eq!(fake.lock().unwrap().installs, 1);

    let fake = Arc::new(Mutex::new(Fake { driver: Some(None), install_error: Some("no permission".into()), ..Fake::default() }));
    let flasher = Flasher::start(job(image()), Box::new(Shared(fake)), || ());
    flasher.install_driver();
    assert_eq!(message(wait_for(&flasher, |_| false)), ("no permission".into(), false));
}

#[test]
fn wrong_devices_are_left_alone() {
    let (state, _, fake) = run(Fake { other: true, ..Fake::default() }, |_| ());
    let (text, erased) = message(state);
    assert!(text.contains("usbstor") && !erased, "{text}");
    assert!(fake.lock().unwrap().memory.iter().all(|b| *b == 0x11));

    let (state, _, fake) = run(Fake { signature: Some([0x58, 0x1E, 0x97, 0x82]), ..Fake::default() }, |_| ());
    let (text, erased) = message(state);
    assert!(text.contains("not an XD75") && !erased, "{text}");
    assert!(fake.lock().unwrap().memory.iter().all(|b| *b == 0x11));
}

#[test]
fn problems_after_erasing_are_reported() {
    let (state, _, fake) = run(Fake { lose_bit: true, ..Fake::default() }, |job| job.flash.verify = true);
    let (text, erased) = message(state);
    assert!(text.contains("0x0805") && erased, "{text}");
    assert!(!fake.lock().unwrap().launched);

    let (state, _, _) = run(Fake { unplug_at: Some(4), ..Fake::default() }, |_| ());
    let (text, erased) = message(state);
    assert!(text.contains("0x0C00") && text.contains("gone") && erased, "{text}");
}

#[test]
fn backup_is_saved_when_possible() {
    let dir = std::env::temp_dir().join(format!("xd75-flash-backup-{}", std::process::id()));
    let file = dir.join("old.hex");
    let (state, notes, _) = run(Fake::default(), |job| {
        job.flash.backup = true;
        job.backup = Some(file.clone());
    });
    assert_eq!(state, State::Done, "{notes:?}");
    let saved = firmware::from_hex(&std::fs::read_to_string(&file).unwrap()).unwrap();
    std::fs::remove_file(&file).unwrap();
    std::fs::remove_dir(&dir).unwrap();
    assert!(saved == [0x11; APP_SIZE]);
}

#[test]
fn backup_problems() {
    // A chip that does not let us read is flashed without a backup.
    let (state, notes, _) = run(Fake { protected: true, ..Fake::default() }, |job| {
        (job.flash.backup, job.flash.verify) = (true, false);
        job.backup = Some(PathBuf::from("Z:/never/written.hex"));
    });
    assert_eq!(state, State::Done, "{notes:?}");
    assert!(notes.iter().any(|n| n.contains("not saved") && n.contains("protected")), "{notes:?}");

    // A backup that cannot be stored stops everything before the erase.
    let blocked = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml/old.hex");
    let (state, _, fake) = run(Fake::default(), |job| {
        job.flash.backup = true;
        job.backup = Some(blocked);
    });
    let (text, erased) = message(state);
    assert!(text.contains("Nothing was changed") && !erased, "{text}");
    assert!(fake.lock().unwrap().memory.iter().all(|b| *b == 0x11));
}

#[test]
fn images_that_do_not_fit_are_refused() {
    for bad in [vec![], vec![0xFF; 100], vec![0; APP_SIZE + 2]] {
        let (state, _, fake) = run(Fake::default(), |job| job.image = bad);
        assert!(!message(state).1);
        assert!(fake.lock().unwrap().memory.iter().all(|b| *b == 0x11));
    }
}

#[test]
fn steps_are_in_order() {
    assert!(Step::ALL.is_sorted());
}
