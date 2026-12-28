//! The dialog that leads through flashing.

use super::board;
use super::theme::{self, ACCENT, BAD, GOOD, LINE, WARN, WEAK};
use crate::flasher::{Backend, Flasher, Job, State, Step};
use crate::keyboard::COLS;
use crate::keycodes::Action;
use crate::layout::{Flash, Layout};
use eframe::egui::{self, Color32, Context, ProgressBar, RichText, Sense, Stroke, Ui, pos2, vec2};
use std::path::PathBuf;

/// Everything needed to flash, and to try again.
pub struct Plan {
    /// What is written, for the heading.
    pub what: String,
    pub image: Vec<u8>,
    pub flash: Flash,
    pub backup: Option<PathBuf>,
    pub expect: Option<(u16, u16)>,
    pub shortcut: Option<Shortcut>,
}

/// Keys that put the keyboard in flash mode, if its firmware has them.
pub struct Shortcut {
    pub text: String,
    pub keys: Vec<usize>,
}

impl Shortcut {
    pub fn find(layout: &Layout) -> Option<Self> {
        let (layer, row, col) = layout.reset_key()?;
        let reset = row * COLS + col;
        let place = |key: usize| format!("row {}, key {}", key / COLS + 1, key % COLS + 1);
        if layer == 0 {
            return Some(Self { text: format!("press Flash Mode ({})", place(reset)), keys: vec![reset] });
        }
        // The way there has to start on the base layer to be easy to explain.
        let (key, action) = layout.layers[0].keys.iter().map(|k| Action::decode(*k)).enumerate().find(|(_, a)| a.layer() == Some(layer as u8))?;
        let verb = match action {
            Action::Momentary(_) | Action::LayerTap { .. } | Action::TapToggle(_) | Action::LayerMod { .. } => "hold",
            _ => "tap",
        };
        let name = &layout.layers[layer].name;
        Some(Self { text: format!("{verb} {name} ({}) and press Flash Mode ({})", place(key), place(reset)), keys: vec![key, reset] })
    }
}

pub struct Dialog {
    plan: Plan,
    flasher: Flasher,
    /// The latest step seen, to show where it failed.
    reached: Option<Step>,
}

impl Dialog {
    pub fn start(ctx: &Context, plan: Plan, backend: Box<dyn Backend>) -> Self {
        let ctx = ctx.clone();
        let job = Job { image: plan.image.clone(), flash: plan.flash.clone(), backup: plan.backup.clone(), expect: plan.expect };
        let flasher = Flasher::start(job, backend, move || ctx.request_repaint());
        Self { plan, flasher, reached: None }
    }

    /// Whether stopping now would leave the keyboard without firmware.
    pub fn is_busy(&self) -> bool {
        matches!(self.flasher.status().state, State::Working(..) | State::InstallingDriver)
    }

    /// Shows the dialog. Returns whether it stays open.
    pub fn show(&mut self, ctx: &Context, new_backend: impl FnOnce() -> Box<dyn Backend>) -> bool {
        let status = self.flasher.status();
        if let State::Working(step, _) = status.state {
            self.reached = Some(step);
        }
        let (mut open, mut again) = (true, false);
        let modal = theme::modal(ctx, "flash").show(ctx, |ui| {
            ui.set_width(540.0);
            ui.heading(format!("Flash {}", self.plan.what));
            ui.add_space(6.0);
            self.steps(ui, &status.state);
            ui.add_space(8.0);
            match &status.state {
                State::Waiting => self.instructions(ui),
                State::AskDriver { current } => {
                    ui.label(RichText::new("The keyboard is in flash mode, but Windows has no driver for it").font(theme::bold(16.0)));
                    if let Some(current) = current {
                        theme::hint(ui, format!("It uses the driver \"{current}\", which does not work with this app."));
                    }
                    ui.label("Windows comes with the right one (WinUSB). It has to be chosen for flash mode once, which needs administrator rights. The keyboard's normal mode is not affected.");
                    if ui.add(theme::primary("Install driver")).clicked() {
                        self.flasher.install_driver();
                    }
                }
                State::InstallingDriver => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Installing the driver. Answer Yes when Windows asks for permission.");
                    });
                }
                State::Working(step, part) => {
                    ui.add(ProgressBar::new(*part).fill(theme::ACCENT_DARK).text(format!("{}  {:.0} %", step.name(), part * 100.0)));
                    ui.colored_label(WARN, "Do not unplug the keyboard now");
                }
                State::Done => {
                    ui.label(RichText::new("Done").font(theme::bold(18.0)).color(GOOD));
                    ui.label(if self.plan.flash.restart { "The new firmware is on the keyboard." } else { "The new firmware is on the keyboard. Unplug it and plug it in again to start it." });
                }
                State::Failed { message, erased } => {
                    ui.label(RichText::new("That did not work").font(theme::bold(18.0)).color(BAD));
                    ui.label(message);
                    theme::hint(ui, if *erased {
                        "The keyboard has no working firmware now, but nothing is lost: it stays in flash mode. Try again, and unplug and replug it first if that does not help."
                    } else {
                        "The firmware on the keyboard was not changed."
                    });
                }
                State::Cancelled => open = false,
            }
            for note in &status.notes {
                theme::hint(ui, note);
            }
            ui.add_space(10.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match status.state {
                State::Waiting | State::AskDriver { .. } => {
                    if ui.button("Cancel").clicked() {
                        self.flasher.cancel();
                        open = false;
                    }
                }
                State::Done => open &= !ui.add(theme::primary("Close")).clicked(),
                State::Failed { .. } => {
                    again = ui.add(theme::primary("Try again")).clicked();
                    open &= !ui.button("Close").clicked();
                }
                _ => {}
            });
        });
        // Escape closes it, but not a click beside it.
        if modal.should_close() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !self.is_busy() {
            self.flasher.cancel();
            open = false;
        }
        if again {
            let plan = &self.plan;
            let job = Job { image: plan.image.clone(), flash: plan.flash.clone(), backup: plan.backup.clone(), expect: plan.expect };
            let wake = ctx.clone();
            self.flasher = Flasher::start(job, new_backend(), move || wake.request_repaint());
            self.reached = None;
        }
        open
    }

    fn instructions(&self, ui: &mut Ui) {
        ui.label(RichText::new("Put the keyboard in flash mode").font(theme::bold(16.0)));
        ui.label("Plug it in and press the reset button on the keyboard itself. The lights go out, and this continues on its own.");
        if let Some(shortcut) = &self.plan.shortcut {
            ui.add_space(4.0);
            ui.label(format!("Or {}, if the firmware that is on it now has those keys:", shortcut.text));
            let pulse = (ui.input(|i| i.time) * 3.0).sin() as f32 * 0.5 + 0.5;
            ui.vertical_centered(|ui| board::mini(ui, 380.0, &shortcut.keys, pulse));
        }
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(RichText::new(format!("Waiting for USB device {:04X}:{:04X}", self.plan.flash.bootloader_vendor_id, self.plan.flash.bootloader_product_id)).color(WEAK));
        });
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(40));
    }

    /// A line of dots: finished steps, the current one, and those to come.
    fn steps(&self, ui: &mut Ui, state: &State) {
        let steps: Vec<Step> = Step::ALL.into_iter().filter(|s| s.applies_to(&self.plan.flash)).collect();
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
        let painter = ui.painter();
        let width = rect.width() / steps.len() as f32;
        let x = |i: usize| rect.left() + width * (i as f32 + 0.5);
        let y = rect.top() + 12.0;
        let failed = matches!(state, State::Failed { .. });
        let current = match state {
            State::Done => steps.len(),
            State::Working(step, _) => steps.iter().position(|s| s == step).unwrap_or(0),
            State::Failed { .. } => self.reached.and_then(|r| steps.iter().position(|s| *s == r)).unwrap_or(0),
            _ => 0,
        };
        for (i, step) in steps.iter().enumerate() {
            if i > 0 {
                let color = if i <= current { ACCENT } else { LINE };
                painter.line_segment([pos2(x(i - 1) + 11.0, y), pos2(x(i) - 11.0, y)], Stroke::new(2.0, color));
            }
            let center = pos2(x(i), y);
            let (fill, edge) = match i.cmp(&current) {
                std::cmp::Ordering::Less => (GOOD, GOOD),
                std::cmp::Ordering::Equal if failed => (BAD, BAD),
                std::cmp::Ordering::Equal => (theme::ACCENT_DARK, ACCENT),
                std::cmp::Ordering::Greater => (theme::RAISED, LINE),
            };
            painter.circle(center, 10.0, fill, Stroke::new(2.0, edge));
            let mark = Stroke::new(2.0, Color32::from_rgb(0x10, 0x20, 0x18));
            if i < current {
                painter.line(vec![center + vec2(-4.0, 0.0), center + vec2(-1.0, 3.5), center + vec2(4.5, -3.5)], mark);
            } else if i == current && failed {
                painter.line_segment([center + vec2(-3.5, -3.5), center + vec2(3.5, 3.5)], mark);
                painter.line_segment([center + vec2(-3.5, 3.5), center + vec2(3.5, -3.5)], mark);
            }
            let name = match step {
                Step::Backup => "Save old",
                Step::Restart => "Restart",
                step => step.name(),
            };
            painter.text(pos2(x(i), y + 25.0), egui::Align2::CENTER_CENTER, name, theme::regular(12.5), if i == current { theme::TEXT } else { WEAK });
        }
    }
}
