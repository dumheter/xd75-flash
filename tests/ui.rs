//! Uses the window like a person would. With XD75_SHOTS set to a folder,
//! screenshots are saved there.

mod bootloader;
#[allow(dead_code)]
mod emulator;

use bootloader::{Emulated, with_bootloader};
use eframe::egui::{self, Key, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use emulator::Avr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use xd75_flash::app::App;
use xd75_flash::dfu::Transport;
use xd75_flash::flasher::{Backend, Presence};
use xd75_flash::keycodes::{self, Keycode};
use xd75_flash::layout::{Effect, Layout};

/// A computer to which no keyboard in flash mode is connected.
struct Nothing;

impl Backend for Nothing {
    fn look(&mut self, _: u16, _: u16) -> Result<Presence, String> {
        Ok(Presence::Absent)
    }
    fn open(&mut self, _: u16, _: u16) -> Result<Box<dyn Transport>, String> {
        Err("there is no keyboard".into())
    }
    fn install_driver(&mut self, _: u16, _: u16) -> Result<(), String> {
        unreachable!()
    }
}

struct Window {
    harness: Harness<'static, App>,
    dir: PathBuf,
}

impl Drop for Window {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Window {
    fn open(name: &str, layouts: &[Layout], backend: fn() -> Box<dyn Backend>) -> Self {
        Self::sized(name, layouts, backend, 1360.0, 900.0)
    }

    fn sized(name: &str, layouts: &[Layout], backend: fn() -> Box<dyn Backend>, width: f32, height: f32) -> Self {
        let dir = std::env::temp_dir().join(format!("xd75-flash-test-ui-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for layout in layouts {
            std::fs::write(dir.join(format!("{}.toml", layout.name)), layout.to_toml()).unwrap();
        }
        let folder = dir.clone();
        let harness = Harness::builder().with_size(vec2(width, height)).wgpu().build_eframe(move |cc| App::new(&cc.egui_ctx, &folder, backend));
        let mut window = Self { harness, dir };
        window.settle();
        window
    }

    /// Runs long enough for edits to be saved.
    fn settle(&mut self) {
        self.harness.run_steps(6);
    }

    fn click(&mut self, label: &str) {
        self.harness.get_by_label(label).click();
        self.settle();
    }

    fn click_key(&mut self, row: usize, key: usize) {
        self.click_containing(&format!("Key {key} in row {row}:"));
    }

    fn click_containing(&mut self, label: &str) {
        self.harness.get_by_label_contains(label).click();
        self.settle();
    }

    fn has(&self, label: &str) -> bool {
        self.harness.query_all_by_label_contains(label).next().is_some()
    }

    fn type_text(&mut self, label: &str, text: &str) {
        self.harness.get_by_label(label).focus();
        self.settle();
        self.harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
        self.settle();
        self.harness.get_by_label(label).type_text(text);
        self.settle();
    }

    fn enter(&mut self) {
        self.harness.key_press(Key::Enter);
        self.settle();
    }

    /// Lets the 0.3 s before saving pass, and reads the file.
    fn saved(&mut self, name: &str) -> Layout {
        self.harness.run_steps(30);
        let path = self.dir.join(format!("{name}.toml"));
        Layout::from_toml(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))).unwrap()
    }

    fn shot(&mut self, name: &str) {
        self.settle();
        if let Some(dir) = std::env::var_os("XD75_SHOTS") {
            let dir = PathBuf::from(dir);
            std::fs::create_dir_all(&dir).unwrap();
            self.harness.render().unwrap().save(dir.join(format!("{name}.png"))).unwrap();
        }
    }
}

fn nothing() -> Box<dyn Backend> {
    Box::new(Nothing)
}

fn code(name: &str) -> Keycode {
    keycodes::parse(name).unwrap()
}

#[test]
fn keys_are_assigned_and_saved() {
    let mut window = Window::open("keys", &[], nothing);
    window.shot("keys");
    // The first start creates the layout from the QMK keymap.
    assert_eq!(window.saved("dumheter"), Layout::dumheter("dumheter"));

    window.click_key(2, 3);
    window.click("KC_Z");
    assert_eq!(window.saved("dumheter").layers[0].keys[17], code("KC_Z"));

    // Undo, then redo, from the keyboard.
    window.harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    assert_eq!(window.saved("dumheter").layers[0].keys[17], code("KC_W"));
    window.harness.key_press_modifiers(Modifiers::COMMAND, Key::Y);
    assert_eq!(window.saved("dumheter").layers[0].keys[17], code("KC_Z"));

    // A key by its QMK name.
    window.type_text("QMK code", "LT(1,KC_SPC)");
    window.enter();
    assert_eq!(window.saved("dumheter").layers[0].keys[17], code("LT(1,KC_SPC)"));
    window.shot("inspector");
    window.type_text("QMK code", "KC_NONSENSE");
    window.enter();
    assert!(window.has("unknown key"));
    assert_eq!(window.saved("dumheter").layers[0].keys[17], code("LT(1,KC_SPC)"));

    // Modifiers and tap/hold, on the first key.
    window.click_key(2, 2);
    window.click("With modifiers");
    window.click("Shift");
    assert_eq!(window.saved("dumheter").layers[0].keys[16], code("LCTL(LSFT(KC_Q))"));
    window.click("Tap / hold");
    assert_eq!(window.saved("dumheter").layers[0].keys[16], code("LCTL_T(KC_Q)"));

    // Copy and paste, and moving with the arrow keys.
    window.harness.event(egui::Event::Copy);
    window.harness.key_press(Key::ArrowDown);
    window.settle();
    window.harness.key_press_modifiers(Modifiers::COMMAND, Key::V);
    assert_eq!(window.saved("dumheter").layers[0].keys[31], code("LCTL_T(KC_Q)"));
}

#[test]
fn keys_are_dragged() {
    let mut window = Window::open("drag", &[], nothing);
    let at = |window: &Window, label: &str| window.harness.get_by(|n| n.label().is_some_and(|l| l == label || label.ends_with(':') && l.starts_with(label))).rect().center();
    let mut drag = |from: &str, to: &str, shot: &str| {
        let (from, to) = (at(&window, from), at(&window, to));
        window.harness.drag_at(from);
        window.harness.run_steps(2);
        window.harness.hover_at(from + vec2(12.0, 12.0));
        window.harness.run_steps(2);
        window.harness.hover_at(to);
        window.harness.run_steps(3);
        window.shot(shot);
        window.harness.drop_at(to);
        window.settle();
        window.saved("dumheter")
    };
    let layout = drag("Key 2 in row 2:", "Key 3 in row 2:", "drag");
    assert_eq!(layout.layers[0].keys[16..18], [code("KC_W"), code("KC_Q")]);
    let layout = drag("KC_ENT", "Key 1 in row 3:", "drag-code");
    assert_eq!(layout.layers[0].keys[30], code("KC_ENT"));
}

#[test]
fn layers_are_edited() {
    let mut window = Window::open("layers", &[], nothing);
    window.click("Fn");
    window.shot("layer");
    window.click_key(1, 2);
    window.click("Transparent");
    assert_eq!(window.saved("dumheter").layers[1].keys[1], code("KC_TRNS"));

    window.click("+  New layer");
    window.type_text("Name", "Games");
    window.shot("rename-layer");
    window.enter();
    let layout = window.saved("dumheter");
    assert_eq!(layout.layers[3].name, "Games");
    assert!(layout.layers[3].keys.iter().all(|k| *k == code("KC_TRNS")));
    assert!(window.has("No key leads to layer \"Games\""));

    // A key that leads there takes the warning away.
    window.click("Colemak");
    window.click_key(5, 15);
    window.click("Layers");
    window.shot("layer-keys");
    window.harness.get_by_label("MO(3)").scroll_to_me();
    window.harness.run_steps(40);
    window.click("MO(3)");
    assert_eq!(window.saved("dumheter").layers[0].keys[74], code("MO(3)"));
    assert!(!window.has("No key leads to layer"));

    // Moving a layer up keeps the key pointing at it.
    window.click("Options for Games");
    window.click("Move up");
    let layout = window.saved("dumheter");
    assert_eq!((layout.layers[2].name.as_str(), layout.layers[0].keys[74]), ("Games", code("MO(2)")));
    window.click("Options for Games");
    window.click("Delete");
    let layout = window.saved("dumheter");
    assert_eq!((layout.layers.len(), layout.layers[0].keys[74]), (3, code("KC_NO")));
}

#[test]
fn layouts_are_managed() {
    let mut window = Window::open("layouts", &[], nothing);
    window.click("+  New layout");
    window.type_text("Name", "dumheter");
    assert!(window.has("There is already a layout with this name"));
    window.type_text("Name", "Work: 2");
    window.shot("new-layout");
    window.click("Create");
    let layout = window.saved("Work_ 2");
    assert_eq!((layout.name.as_str(), layout.layers.len()), ("Work: 2", 2));

    window.click("Options for Work: 2");
    window.click("Rename");
    window.type_text("Name", "Home");
    window.enter();
    assert_eq!(window.saved("Home").name, "Home");
    assert!(!window.dir.join("Work_ 2.toml").exists());

    window.click("Options for Home");
    window.click("Duplicate");
    assert_eq!(window.saved("Home copy").name, "Home copy");
    window.click("Options for Home copy");
    window.click("Delete");
    window.shot("delete-layout");
    // The one in the dialog, as the menu is closed.
    window.click("Delete");
    assert!(!window.dir.join("Home copy.toml").exists());
    assert!(window.dir.join("Home.toml").exists());

    // Changes by other programs show up when the window comes to the front.
    std::fs::write(window.dir.join("Other.toml"), Layout::new("Other", "xd75").to_toml()).unwrap();
    std::fs::write(window.dir.join("Broken.toml"), "keyboard = 5").unwrap();
    window.harness.event(egui::Event::WindowFocused(true));
    window.settle();
    assert!(window.has("Other") && window.has("Broken.toml has an error"));

    // Without any layout, the window offers to make one.
    for name in ["Other", "Home", "dumheter"] {
        window.click(&format!("Options for {name}"));
        window.click("Delete");
        window.click("Delete");
    }
    window.shot("empty");
    assert!(window.has("No layouts yet"));
}

#[test]
fn lights_are_edited() {
    let mut layout = Layout::dumheter("Glow");
    layout.underglow.hue = 300;
    layout.layers[1].colors = [Some([255, 90, 0]), Some([255, 0, 0]), Some([255, 190, 0]), None, None, None];
    let mut window = Window::open("lights", &[layout], nothing);
    window.click("Lights");
    window.click("Fn");
    window.shot("lights");
    window.click("Select LED 5");
    window.click("Select LED 6");
    window.click("Colour #00FF3C");
    assert_eq!(window.saved("Glow").layers[1].colors[3..], [None, Some([0, 255, 60]), Some([0, 255, 60])]);
    window.click("No change");
    assert_eq!(window.saved("Glow").layers[1].colors[3..], [None; 3]);

    window.click("Caps Lock");
    window.click("Colour #FF0000");
    window.shot("caps-lock");
    assert_eq!(window.saved("Glow").lock_colors.caps, [None, None, None, None, Some([255, 0, 0]), Some([255, 0, 0])]);

    window.click("never on");
    window.click("Layer Fn is active");
    window.shot("light-menu");
    assert_eq!(window.saved("Glow").indicators.backlight.layers, 2);
    window.harness.key_press(Key::Escape);
    window.settle();

    window.harness.get_by_value("Static").click();
    window.settle();
    window.click("Rainbow swirl");
    window.shot("swirl");
    assert_eq!(window.saved("Glow").underglow.effect, Effect::Swirl);
}

#[test]
fn usb_details_are_edited() {
    let mut window = Window::open("usb", &[], nothing);
    window.click("USB and flashing");
    window.shot("usb");
    window.type_text("Product name", "My keyboard");
    // As long as the firmware allows.
    window.type_text("Manufacturer", "abcdefghijklmnopqrstuvwxyz0123456789");
    let usb = window.saved("dumheter").usb;
    assert_eq!((usb.product.as_str(), usb.manufacturer.as_str()), ("My keyboard", "abcdefghijklmnopqrstuvwxyz01234"));
    window.click("Verify after writing");
    assert!(!window.saved("dumheter").flash.verify);
    window.click("Settings");
    window.shot("settings");
    window.click("N-key rollover");
    assert!(window.saved("dumheter").keys.nkro);
}

#[test]
fn small_windows_work() {
    let mut window = Window::sized("small", &[], nothing, 1120.0, 700.0);
    window.shot("small-keys");
    window.click("Lights");
    window.shot("small-lights");
    window.click("USB and flashing");
    window.shot("small-usb");
}

/// Everything from clicking a key to that key working on the keyboard.
#[test]
fn a_new_layout_reaches_the_keyboard() {
    static KEYBOARD: OnceLock<Arc<Mutex<Avr>>> = OnceLock::new();
    let Some(mut avr) = with_bootloader() else { return };
    avr.load(&xd75_flash::firmware::build(&Layout::dumheter("old"), 1).unwrap());
    let avr = KEYBOARD.get_or_init(|| Arc::new(Mutex::new(avr)));

    let mut window = Window::open("flash", &[], || Box::new(Emulated(Arc::clone(KEYBOARD.get().unwrap()))));
    window.click_key(2, 2);
    window.click("KC_Z");
    window.click("Flash keyboard");
    assert!(window.has("Put the keyboard in flash mode"));
    window.shot("flash-waiting");

    avr.lock().unwrap().press_reset_button();
    let start = Instant::now();
    let mut working = false;
    while !window.has("The new firmware is on the keyboard") {
        assert!(start.elapsed() < Duration::from_secs(60) && !window.has("That did not work"));
        if !working && window.has("Do not unplug") {
            working = true;
            window.shot("flash-working");
        }
        std::thread::sleep(Duration::from_millis(5));
        window.harness.step();
    }
    assert!(working);
    window.shot("flash-done");
    window.click("Close");

    let mut avr = avr.lock().unwrap();
    avr.enumerate().unwrap();
    avr.run_ms(1300);
    while avr.interrupt_in(1).is_some() {
        avr.run_ms(2);
    }
    avr.pressed = vec![(1, 1)];
    avr.run_ms(60);
    let report = avr.interrupt_in(1).unwrap();
    assert!(report.contains(&(code("KC_Z") as u8)), "{report:?}");
}
