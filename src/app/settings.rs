//! The USB and Settings tabs.

use super::theme;
use crate::keycodes::Language;
use crate::layout::{Flash, KeyBehaviour, Layout, MAX_USB_TEXT, Mouse, Usb, parse_hex_u16};
use eframe::egui::{self, ComboBox, DragValue, Grid, ScrollArea, TextEdit, Ui};

fn form(ui: &mut Ui, id: &str, rows: impl FnOnce(&mut Ui)) {
    Grid::new(id).num_columns(2).spacing([16.0, 10.0]).min_col_width(130.0).show(ui, rows);
}

/// Side by side only where both sides fit.
fn columns(ui: &Ui) -> usize {
    if ui.available_width() < 960.0 { 1 } else { 2 }
}

/// One line of a form: name, field and explanation.
fn row(ui: &mut Ui, name: &str, about: &str, field: impl FnOnce(&mut Ui) -> egui::Response) {
    row_with(ui, name, about, |ui, label| {
        field(ui).labelled_by(label);
    });
}

/// The same for a switch, which has text of its own.
fn choice(ui: &mut Ui, name: &str, about: &str, on: &mut bool, text: &str) {
    row_with(ui, name, about, |ui, _| {
        theme::switch(ui, on, text);
    });
}

fn row_with(ui: &mut Ui, name: &str, about: &str, field: impl FnOnce(&mut Ui, egui::Id)) {
    // Level with the field, not with the middle of field and explanation.
    let label = ui
        .vertical(|ui| {
            ui.add_space(4.0);
            ui.label(name)
        })
        .inner
        .on_hover_text(about);
    ui.vertical(|ui| {
        field(ui, label.id);
        if !about.is_empty() {
            theme::hint(ui, about);
        }
    });
    ui.end_row();
}

fn text(ui: &mut Ui, value: &mut String) -> egui::Response {
    let response = ui.add(TextEdit::singleline(value).desired_width(260.0));
    while value.encode_utf16().count() > MAX_USB_TEXT {
        value.pop();
    }
    response
}

fn hex(ui: &mut Ui, value: &mut u16) -> egui::Response {
    ui.add(DragValue::new(value).speed(0.0).range(0..=0xFFFF).custom_formatter(|v, _| format!("0x{:04X}", v as u16)).custom_parser(|t| parse_hex_u16(t).map(f64::from)))
}

/// Binary-coded decimal, shown as 1.23.
fn version(ui: &mut Ui, value: &mut u16) -> egui::Response {
    ui.add(DragValue::new(value).speed(0.0).custom_formatter(|v, _| format!("{:x}.{:02x}", v as u16 >> 8, v as u16 & 0xFF)).custom_parser(parse_version))
}

fn parse_version(text: &str) -> Option<f64> {
    let (major, minor) = text.trim().split_once('.').unwrap_or((text.trim(), "0"));
    let digits = |t: &str| (!t.is_empty() && t.len() <= 2 && t.bytes().all(|b| b.is_ascii_digit())).then(|| u16::from_str_radix(t, 16).ok()).flatten();
    // 1.2 means 1.20.
    let minor = if minor.len() == 1 && text.contains('.') { format!("{minor}0") } else { minor.to_owned() };
    Some(f64::from(digits(major)? << 8 | digits(&minor)?))
}

pub fn usb(ui: &mut Ui, layout: &mut Layout) {
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let columns = columns(ui);
        ui.columns(columns, |ui| {
            let usb = &mut layout.usb;
            theme::card(&mut ui[0], "What the keyboard tells the computer", |ui| {
                form(ui, "usb", |ui| {
                    row(ui, "Product name", "The name Windows shows", |ui| text(ui, &mut usb.product));
                    row(ui, "Manufacturer", "", |ui| text(ui, &mut usb.manufacturer));
                    row(ui, "Serial number", "Tells two keyboards of the same kind apart", |ui| text(ui, &mut usb.serial));
                    row(ui, "Vendor ID", "Hexadecimal", |ui| hex(ui, &mut usb.vendor_id));
                    row(ui, "Product ID", "Hexadecimal. Windows keeps settings per vendor and product ID", |ui| hex(ui, &mut usb.product_id));
                    row(ui, "Version", "", |ui| version(ui, &mut usb.device_version));
                    row(ui, "Maximum power", "What the keyboard may draw. The RGB LEDs need most of it", |ui| ui.add(DragValue::new(&mut usb.max_power_ma).range(20..=500).suffix(" mA")));
                    row(ui, "Polling interval", "How often the computer asks for key presses. Lower is faster", |ui| {
                        ui.add(DragValue::new(&mut usb.polling_interval_ms).range(1..=255).speed(0.1).suffix(" ms"))
                    });
                    choice(ui, "Wake the computer", "", &mut usb.remote_wakeup, "A key press wakes it from sleep");
                });
                reset(ui, usb, Usb::default());
            });
            let flash = &mut layout.flash;
            theme::card(&mut ui[columns - 1], "Flashing", |ui| {
                form(ui, "flash", |ui| {
                    row(ui, "Bootloader vendor ID", "How the keyboard shows up in flash mode", |ui| hex(ui, &mut flash.bootloader_vendor_id));
                    row(ui, "Bootloader product ID", "03EB:2FF4 is the ATmega32U4 chip that the XD75 has", |ui| hex(ui, &mut flash.bootloader_product_id));
                    choice(ui, "Check", "Reads everything back and compares it", &mut flash.verify, "Verify after writing");
                    choice(ui, "Restart", "Otherwise it stays in flash mode until you unplug it", &mut flash.restart, "Start the keyboard afterwards");
                    choice(ui, "Backup", "Saves it to the backups folder next to the app. The bootloader that the XD75 comes with does not allow this, only some others do. If it is refused, flashing continues without it", &mut flash.backup, "Try to save the old firmware first");
                });
                reset(ui, flash, Flash::default());
            });
        });
    });
}

pub fn settings(ui: &mut Ui, layout: &mut Layout) {
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let columns = columns(ui);
        ui.columns(columns, |ui| {
            theme::card(&mut ui[0], "Keycaps", |ui| {
                form(ui, "caps", |ui| {
                    row(ui, "Windows language", "The keyboard language set in Windows decides what the keys type. This only changes what is drawn here", |ui| language(ui, &mut layout.language));
                });
            });
            ui[0].add_space(8.0);
            let keys = &mut layout.keys;
            theme::card(&mut ui[0], "Keys", |ui| {
                form(ui, "keys", |ui| {
                    row(ui, "Debounce", "Raise it if keys sometimes register twice", |ui| ui.add(DragValue::new(&mut keys.debounce_ms).range(0..=100).speed(0.1).suffix(" ms")));
                    row(ui, "Tap or hold", "Tap / hold keys count as held after this long", |ui| ui.add(DragValue::new(&mut keys.tapping_term_ms).range(50..=1000).suffix(" ms")));
                    row(ui, "Taps to turn on", "For layer keys of the kind \"hold/taps\"", |ui| ui.add(DragValue::new(&mut keys.taps_to_toggle).range(1..=20).speed(0.05)));
                    choice(ui, "Rollover", "Without it, at most 6 keys plus modifiers count at once. Some BIOS menus need it off", &mut keys.nkro, "N-key rollover");
                    choice(ui, "Command keys", "Both Shift keys and H type a list of commands for the keyboard itself", &mut keys.command, "Both Shift keys + a letter");
                    choice(ui, "Sleep", "", &mut keys.lights_off_in_sleep, "Turn off all lights while the computer sleeps");
                });
                reset(ui, keys, KeyBehaviour::default());
            });
            let mouse = &mut layout.mouse;
            theme::card(&mut ui[columns - 1], "Mouse keys", |ui| {
                form(ui, "mouse", |ui| {
                    row(ui, "Delay", "Before a held key starts moving the pointer steadily", |ui| {
                        let response = ui.add(DragValue::new(&mut mouse.delay_ms).range(0..=2550).suffix(" ms"));
                        // The firmware counts in steps of 10 ms.
                        mouse.delay_ms = mouse.delay_ms / 10 * 10;
                        response
                    });
                    row(ui, "Interval", "Between steps. Lower is smoother and faster", |ui| ui.add(DragValue::new(&mut mouse.interval_ms).range(1..=255).suffix(" ms")));
                    row(ui, "Top speed", "", |ui| ui.add(DragValue::new(&mut mouse.max_speed).range(1..=127)));
                    row(ui, "Steps to top speed", "", |ui| ui.add(DragValue::new(&mut mouse.time_to_max).range(1..=255)));
                    row(ui, "Wheel top speed", "", |ui| ui.add(DragValue::new(&mut mouse.wheel_max_speed).range(1..=127)));
                    row(ui, "Wheel steps to top", "", |ui| ui.add(DragValue::new(&mut mouse.wheel_time_to_max).range(1..=255)));
                });
                reset(ui, mouse, Mouse::default());
            });
        });
    });
}

pub fn language(ui: &mut Ui, language: &mut Language) -> egui::Response {
    ComboBox::from_id_salt("language")
        .selected_text(language.name())
        .show_ui(ui, |ui| {
            for l in Language::ALL {
                ui.selectable_value(language, l, l.name());
            }
        })
        .response
}

fn reset<T: PartialEq>(ui: &mut Ui, value: &mut T, default: T) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui.add_enabled(*value != default, egui::Button::new("Reset to defaults")).clicked() {
            *value = default;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_decimal() {
        assert_eq!(parse_version("1.23"), Some(0x0123 as f64));
        assert_eq!(parse_version("0.01"), Some(1.0));
        assert_eq!(parse_version("2"), Some(0x0200 as f64));
        assert_eq!(parse_version("1.2"), Some(0x0120 as f64));
        assert_eq!(parse_version("1.x"), None);
        assert_eq!(parse_version("123.4"), None);
    }
}
