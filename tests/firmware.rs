//! Runs the firmware that the app builds, in an emulated keyboard.

mod emulator;

use emulator::{Avr, UsbFault};
use xd75_flash::firmware;
use xd75_flash::keyboard::COLS;
use xd75_flash::keycodes::parse;
use xd75_flash::layout::{Effect, Layer, Layout};

const KEYBOARD: usize = 1;
const SHARED: usize = 2;

/// QMK waits for a second before it looks at the keys.
const START: u64 = 1300;

fn plugged_in(layout: &Layout) -> Avr {
    let mut avr = Avr::new();
    avr.load(&firmware::build(layout, 1).unwrap());
    avr.enumerate().unwrap();
    avr.run_ms(START);
    drain(&mut avr);
    avr
}

fn drain(avr: &mut Avr) {
    for endpoint in [KEYBOARD, SHARED] {
        while avr.interrupt_in(endpoint).is_some() {
            avr.run_ms(2);
        }
    }
}

/// Runs for a while and collects what an endpoint sends.
fn reports(avr: &mut Avr, endpoint: usize, ms: u64) -> Vec<Vec<u8>> {
    let mut all = Vec::new();
    for _ in 0..ms {
        avr.run_ms(1);
        all.extend(avr.interrupt_in(endpoint));
    }
    all
}

/// The modifiers and keys of the last keyboard report.
fn held(avr: &mut Avr, ms: u64) -> (u8, Vec<u8>) {
    let last = reports(avr, KEYBOARD, ms).pop().expect("no keyboard report");
    (last[0], last[2..].iter().copied().filter(|k| *k != 0).collect())
}

fn set_key(layout: &mut Layout, layer: usize, row: usize, col: usize, key: &str) {
    layout.layers[layer].keys[row * COLS + col] = parse(key).unwrap();
}

fn text(avr: &mut Avr, index: u8) -> Result<String, UsbFault> {
    let bytes = avr.descriptor(3, index, 0x0409, 255)?;
    assert_eq!((bytes[0] as usize, bytes[1]), (bytes.len(), 3));
    Ok(String::from_utf16(&bytes[2..].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).unwrap())
}

#[test]
fn usb_details_come_from_the_layout() {
    let mut layout = Layout::dumheter("test");
    let usb = &mut layout.usb;
    usb.product = "Mitt tangentbord åäö 🎹".into();
    usb.manufacturer = "0123456789012345678901234567890".into(); // the most that fits
    usb.serial = "SN-42".into();
    usb.vendor_id = 0x1234;
    usb.product_id = 0xABCD;
    usb.device_version = 0x0203;
    usb.max_power_ma = 320;
    usb.polling_interval_ms = 1;
    usb.remote_wakeup = false;
    let mut avr = plugged_in(&layout);

    let device = avr.descriptor(1, 0, 0, 18).unwrap();
    assert_eq!(device[8..18], [0x34, 0x12, 0xCD, 0xAB, 0x03, 0x02, 1, 2, 3, 1]);
    assert_eq!(text(&mut avr, 1).unwrap(), layout.usb.manufacturer);
    assert_eq!(text(&mut avr, 2).unwrap(), layout.usb.product);
    assert_eq!(text(&mut avr, 3).unwrap(), layout.usb.serial);

    let head = avr.descriptor(2, 0, 0, 9).unwrap();
    let total = u16::from_le_bytes([head[2], head[3]]);
    let config = avr.descriptor(2, 0, 0, total).unwrap();
    assert_eq!(config.len(), total as usize);
    assert_eq!((config[7], config[8]), (0x80, 160));
    let mut rest = &config[..];
    let mut endpoints = 0;
    while !rest.is_empty() {
        if rest[1] == 5 {
            assert_eq!(rest[6], 1);
            endpoints += 1;
        }
        rest = &rest[rest[0] as usize..];
    }
    assert_eq!(endpoints, 2);
}

#[test]
fn empty_usb_texts_are_left_out() {
    let mut layout = Layout::new("test", "xd75");
    layout.usb.serial.clear();
    let mut avr = plugged_in(&layout);
    let device = avr.descriptor(1, 0, 0, 18).unwrap();
    assert_eq!(device[14..17], [1, 2, 0]);
    assert_eq!(text(&mut avr, 2).unwrap(), "XD75");
}

#[test]
fn every_key_sends_its_own_code() {
    let mut layout = Layout::new("test", "xd75");
    // 75 different plain keys, in an order that shows mixed-up rows or columns.
    let mut codes = (0x04..=0x65).filter(|c| ![0x53, 0x39, 0x47].contains(c));
    layout.layers.truncate(1);
    for key in &mut layout.layers[0].keys {
        *key = codes.next().unwrap();
    }
    let mut avr = plugged_in(&layout);
    for row in 0..5 {
        for col in 0..COLS {
            avr.pressed = vec![(row, col)];
            let expected = layout.layers[0].keys[row * COLS + col] as u8;
            assert_eq!(held(&mut avr, 30), (0, vec![expected]), "row {row}, column {col}");
            avr.pressed.clear();
            assert_eq!(held(&mut avr, 30), (0, vec![]), "row {row}, column {col} released");
        }
    }
}

#[test]
fn layers_work_like_in_the_qmk_firmware() {
    let mut avr = plugged_in(&Layout::dumheter("test"));
    let fn_key = (4, 3);
    avr.pressed = vec![(1, 3)];
    assert_eq!(held(&mut avr, 30), (0, vec![0x09])); // F in Colemak
    avr.pressed = vec![fn_key];
    avr.run_ms(30);
    drain(&mut avr);
    avr.pressed.push((1, 8));
    assert_eq!(held(&mut avr, 30), (0, vec![0x52])); // Fn+U: up
    avr.pressed = vec![fn_key, (1, 7)];
    assert_eq!(held(&mut avr, 30), (0x40, vec![0x24])); // Fn+L: AltGr+7
    avr.pressed.clear();
    avr.run_ms(30);
    drain(&mut avr);

    avr.pressed = vec![(4, 11)]; // turn Qwerty on
    avr.run_ms(30);
    avr.pressed.clear();
    avr.run_ms(30);
    drain(&mut avr);
    avr.pressed = vec![(1, 3)];
    assert_eq!(held(&mut avr, 30), (0, vec![0x08])); // E in Qwerty
    avr.pressed = vec![(4, 1)];
    assert_eq!(held(&mut avr, 30), (0x08, vec![])); // transparent there: Win
}

#[test]
fn the_sixteenth_layer_works() {
    let mut layout = Layout::new("test", "xd75");
    while layout.layers.len() < 16 {
        layout.layers.push(Layer::new("more", 1));
    }
    set_key(&mut layout, 0, 0, 0, "MO(15)");
    set_key(&mut layout, 15, 4, 14, "KC_F24");
    let mut avr = plugged_in(&layout);
    avr.pressed = vec![(0, 0), (4, 14)];
    avr.run_ms(5);
    avr.pressed = vec![(0, 0)];
    avr.run_ms(40);
    drain(&mut avr);
    avr.pressed.push((4, 14));
    assert_eq!(held(&mut avr, 30), (0, vec![0x73]));
}

#[test]
fn tapping_term_and_one_shot_keys() {
    let mut layout = Layout::new("test", "xd75");
    layout.keys.tapping_term_ms = 100;
    set_key(&mut layout, 0, 0, 0, "LCTL_T(KC_A)");
    set_key(&mut layout, 0, 0, 1, "OSM(MOD_LSFT)");
    set_key(&mut layout, 0, 0, 2, "KC_B");
    let mut avr = plugged_in(&layout);

    avr.pressed = vec![(0, 0)];
    let sent = reports(&mut avr, KEYBOARD, 60);
    assert!(sent.is_empty(), "{sent:?}");
    avr.pressed.clear();
    assert!(reports(&mut avr, KEYBOARD, 60).iter().any(|r| r[2] == 0x04), "a tap types A");
    avr.run_ms(100); // holding right after a tap repeats A instead
    drain(&mut avr);
    avr.pressed = vec![(0, 0)];
    assert_eq!(held(&mut avr, 140), (1, vec![]), "holding is Ctrl");
    avr.pressed.clear();
    avr.run_ms(50);
    drain(&mut avr);

    avr.pressed = vec![(0, 1)];
    avr.run_ms(30);
    avr.pressed.clear();
    avr.run_ms(30);
    drain(&mut avr);
    avr.pressed = vec![(0, 2)];
    assert!(reports(&mut avr, KEYBOARD, 40).iter().any(|r| r[0] == 2 && r[2] == 0x05), "one-shot Shift, then B");
    avr.pressed.clear();
    avr.run_ms(30);
    drain(&mut avr);
    avr.pressed = vec![(0, 2)];
    assert_eq!(held(&mut avr, 40), (0, vec![0x05]), "Shift is gone for the second B");
}

#[test]
fn debounce_time_is_used() {
    let mut layout = Layout::new("test", "xd75");
    for (ms, early, late) in [(5, 4, 12), (40, 35, 50)] {
        layout.keys.debounce_ms = ms;
        let mut avr = plugged_in(&layout);
        avr.pressed = vec![(0, 1)];
        assert!(reports(&mut avr, KEYBOARD, early).is_empty(), "{ms} ms: too early");
        assert_eq!(reports(&mut avr, KEYBOARD, late - early).len(), 1, "{ms} ms: too late");
    }
}

#[test]
fn media_mouse_and_nkro() {
    let mut layout = Layout::new("test", "xd75");
    layout.keys.nkro = true;
    set_key(&mut layout, 0, 0, 0, "KC_VOLU");
    set_key(&mut layout, 0, 0, 1, "KC_MS_R");
    let mut avr = plugged_in(&layout);

    avr.pressed = vec![(0, 0)];
    let volume = reports(&mut avr, SHARED, 30);
    assert_eq!(volume, [vec![4, 0xE9, 0]]);
    avr.pressed = vec![(0, 1)];
    let mouse = reports(&mut avr, SHARED, 60);
    assert!(mouse.iter().any(|r| r[0] == 2 && r[2] as i8 > 0 && r[3] == 0), "{mouse:?}");
    avr.pressed.clear();
    avr.run_ms(50);
    drain(&mut avr);

    // Eight keys at once only fit in an NKRO report.
    avr.pressed = (2..10).map(|c| (0, c)).collect();
    let nkro = reports(&mut avr, SHARED, 40).pop().expect("no NKRO report");
    assert_eq!(nkro[0], 5);
    assert_eq!(nkro[2..].iter().map(|b| b.count_ones()).sum::<u32>(), 8);
}

fn set_locks(avr: &mut Avr, locks: u8) {
    avr.control([0x21, 9, 0, 2, 0, 0, 1, 0], &[locks]).unwrap();
    avr.run_ms(30);
}

/// Caps, left, middle and backlight.
fn indicators(avr: &Avr) -> [bool; 4] {
    [!avr.port_b_output(2), !avr.port_f_output(7), avr.port_f_output(4), !avr.port_f_output(5)]
}

#[test]
fn single_colour_lights_follow_layers_and_locks() {
    let mut layout = Layout::dumheter("test");
    layout.indicators.backlight.always = true;
    let mut avr = plugged_in(&layout);
    assert_eq!(indicators(&avr), [false, false, false, true]);
    set_locks(&mut avr, 2);
    assert_eq!(indicators(&avr), [true, false, false, true]);
    set_locks(&mut avr, 1);
    assert_eq!(indicators(&avr), [false, false, false, true]);
    avr.pressed = vec![(4, 3)];
    avr.run_ms(30);
    assert_eq!(indicators(&avr), [false, true, false, true]);
    avr.pressed = vec![(4, 11)]; // toggles when let go
    avr.run_ms(40);
    avr.pressed.clear();
    avr.run_ms(40);
    assert_eq!(indicators(&avr), [false, false, true, true]);

    layout.indicators.caps.invert = true;
    layout.indicators.backlight = Default::default();
    layout.indicators.left.layers = 1;
    let mut avr = plugged_in(&layout);
    assert_eq!(indicators(&avr), [true, true, false, false]);
    set_locks(&mut avr, 2);
    assert_eq!(indicators(&avr), [false, true, false, false]);
}

#[test]
fn rgb_colours_follow_layers_and_locks() {
    let mut layout = Layout::dumheter("test");
    layout.underglow.hue = 120;
    layout.underglow.brightness = 255;
    let (red, blue, dim) = ([255, 0, 0], [0, 0, 255], [128, 128, 0]);
    layout.layers[1].colors = [Some(red), None, Some(dim), None, None, None];
    layout.lock_colors.caps[5] = Some(blue);
    let mut avr = plugged_in(&layout);
    let green = [0, 255, 0];
    assert_eq!(avr.leds, [green; 6]);

    avr.pressed = vec![(4, 3)];
    avr.run_ms(30);
    let olive = firmware::gamma(dim);
    assert!(olive[0] < 128, "the colour goes through the brightness curve");
    assert_eq!(avr.leds, [red, green, olive, green, green, green]);
    set_locks(&mut avr, 2);
    assert_eq!(avr.leds, [red, green, olive, green, green, blue]);

    avr.pressed.push((4, 4)); // RGB_TOG: only the underglow itself goes off
    avr.run_ms(30);
    avr.pressed.pop();
    avr.run_ms(100);
    let off = [0, 0, 0];
    assert_eq!(avr.leds, [red, off, olive, off, off, blue]);
    avr.pressed.clear();
    avr.run_ms(100);
    assert_eq!(avr.leds, [off, off, off, off, off, blue]);
}

#[test]
fn all_effects_run() {
    let check = |effect: Effect| {
        for variant in [1, effect.variants()] {
            let mut layout = Layout::new("test", "xd75");
            layout.underglow.effect = effect;
            layout.underglow.variant = variant;
            let mut avr = plugged_in(&layout);
            let mut frames = Vec::new();
            for _ in 0..120 {
                avr.run_ms(20);
                if frames.last() != Some(&avr.leds) {
                    frames.push(avr.leds.clone());
                }
            }
            let still = matches!(effect, Effect::Static | Effect::Gradient);
            assert_eq!(frames.len() == 1, still, "{effect:?} {variant}: {} frames", frames.len());
            assert!(frames.iter().any(|f| f.iter().any(|l| *l != [0, 0, 0])), "{effect:?} {variant} is dark");
        }
    };
    std::thread::scope(|s| {
        for effect in Effect::ALL {
            s.spawn(move || check(effect));
        }
    });
}

#[test]
fn changes_made_with_keys_last_until_the_next_flash() {
    let mut layout = Layout::dumheter("test");
    layout.underglow.hue = 0;
    let mut avr = plugged_in(&layout);
    let before = avr.leds.clone();
    avr.pressed = vec![(4, 3)];
    avr.run_ms(30);
    avr.pressed.push((1, 6)); // RGB_HUI
    avr.run_ms(30);
    avr.pressed.clear();
    avr.run_ms(30);
    let changed = avr.leds.clone();
    assert_ne!(changed, before);

    let boot = |eeprom: &[u8], id| {
        let mut avr = Avr::new();
        avr.eeprom = eeprom.to_vec();
        avr.load(&firmware::build(&layout, id).unwrap());
        avr.enumerate().unwrap();
        avr.run_ms(START);
        avr.leds.clone()
    };
    assert_eq!(boot(&avr.eeprom, 1), changed, "plugged in again");
    assert_eq!(boot(&avr.eeprom, 2), before, "flashed again");
}

#[test]
fn lights_go_off_while_the_computer_sleeps() {
    let mut layout = Layout::dumheter("test");
    layout.indicators.backlight.always = true;
    let mut avr = plugged_in(&layout);
    let on = avr.leds.clone();
    avr.suspend_bus();
    avr.run_ms(200);
    assert_eq!(avr.leds, [[0; 3]; 6]);
    assert_eq!(indicators(&avr), [false; 4]);
    avr.resume_bus();
    avr.run_ms(300);
    assert_eq!(avr.leds, on);
    assert_eq!(indicators(&avr), [false, false, false, true]);

    layout.keys.lights_off_in_sleep = false;
    let mut avr = plugged_in(&layout);
    avr.suspend_bus();
    avr.run_ms(200);
    assert_eq!(indicators(&avr), [false, false, false, true]);
    assert_eq!(avr.leds, on);
}

#[test]
fn the_flash_mode_key_starts_the_bootloader() {
    let mut avr = plugged_in(&Layout::dumheter("test"));
    // Stand-in for the bootloader: a loop.
    avr.flash[0x7000..0x7002].copy_from_slice(&[0xFF, 0xCF]);
    avr.pressed = vec![(4, 3)];
    avr.run_ms(30);
    avr.pressed.push((4, 10));
    assert!(avr.run_until(5000, |a| a.in_bootloader()));
    assert_eq!(avr.resets, 1);
}
