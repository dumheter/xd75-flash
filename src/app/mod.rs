//! The window.

mod board;
mod dialogs;
mod effects;
mod flash;
mod lights;
mod picker;
mod settings;
mod theme;

use crate::firmware;
use crate::flasher::Backend;
use crate::keyboard::{COLS, KEYS, ROWS};
use crate::keycodes::{KC_NO, KC_TRNS, Keycode};
use crate::layout::{Layout, MAX_LAYERS};
use crate::storage::Library;
use board::{Board, Event};
use dialogs::{Answer, Dialog, Template};
use eframe::egui::{self, Align, CentralPanel, Color32, Context, Frame, Key, KeyboardShortcut, Margin, Modifiers, Panel, RichText, ScrollArea, Stroke, Ui, ViewportCommand, vec2};
use effects::Locks;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tab {
    Keys,
    Lights,
    Usb,
    Settings,
}

/// Seconds without changes before the layout is written.
const SAVE_DELAY: f64 = 0.3;

pub struct App {
    library: Library,
    current: Option<usize>,
    tab: Tab,
    layer: usize,
    selected: Option<usize>,
    clipboard: Option<Keycode>,
    locks: Locks,
    picker: picker::State,
    lights: lights::State,
    history: History,
    /// The layout as of the last frame, and when it last changed.
    seen: Option<Layout>,
    changed_at: Option<f64>,
    dialog: Option<Dialog>,
    flash: Option<flash::Dialog>,
    message: Option<Message>,
    new_backend: fn() -> Box<dyn Backend>,
}

struct Message {
    text: String,
    is_error: bool,
}

/// Earlier and undone versions of the current layout.
#[derive(Default)]
struct History {
    /// The version that the next change is compared with.
    settled: Option<Layout>,
    undo: Vec<Layout>,
    redo: Vec<Layout>,
}

impl History {
    /// Remembers the layout once a change is complete.
    fn settle(&mut self, layout: &Layout) {
        match &self.settled {
            Some(old) if old == layout => {}
            Some(old) => {
                self.undo.push(old.clone());
                if self.undo.len() > 200 {
                    self.undo.remove(0);
                }
                self.redo.clear();
                self.settled = Some(layout.clone());
            }
            None => self.settled = Some(layout.clone()),
        }
    }

    fn step(&mut self, layout: &mut Layout, back: bool) {
        self.settle(layout);
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        if let Some(mut other) = from.pop() {
            to.push(layout.clone());
            // The name belongs to the file, which is not renamed here.
            other.name.clone_from(&layout.name);
            *layout = other;
            self.settled = Some(layout.clone());
        }
    }
}

/// Things that menus and buttons ask for, done after the frame's edits.
enum Command {
    Open(usize),
    New,
    Rename(usize),
    Duplicate(usize),
    Delete(usize),
    ShowFolder,
    Undo,
    Redo,
    Flash,
    FlashFile,
    Export,
}

impl App {
    pub fn new(ctx: &Context, dir: &Path, new_backend: fn() -> Box<dyn Backend>) -> Self {
        theme::install(ctx);
        let (mut library, mut current) = Library::open(dir);
        if library.entries.is_empty() && library.broken.is_empty() {
            current = Some(library.add(Layout::dumheter("dumheter")));
        }
        Self {
            library,
            current,
            tab: Tab::Keys,
            layer: 0,
            selected: Some(0),
            clipboard: None,
            locks: Locks::default(),
            picker: picker::State::default(),
            lights: lights::State::default(),
            history: History::default(),
            seen: None,
            changed_at: None,
            dialog: None,
            flash: None,
            message: None,
            new_backend,
        }
    }

    pub fn save_all(&mut self) {
        self.library.entries.iter_mut().for_each(|e| e.save());
    }

    fn open(&mut self, index: Option<usize>) {
        self.save_all();
        self.current = index.filter(|i| *i < self.library.entries.len());
        self.layer = 0;
        self.selected = Some(0);
        self.history = History::default();
        self.seen = None;
        self.changed_at = None;
    }

    fn fail(&mut self, text: impl Into<String>) {
        self.message = Some(Message { text: text.into(), is_error: true });
    }

    /// Picks up layout files that changed while another window was in front.
    fn refresh(&mut self) {
        self.save_all();
        let path = self.current.map(|i| self.library.entries[i].path.clone());
        self.library.refresh();
        self.current = path.and_then(|p| self.library.entries.iter().position(|e| e.path == p));
        if self.current.is_none() && !self.library.entries.is_empty() {
            self.open(Some(0));
        }
    }

    fn top_bar(&self, ui: &mut Ui, layout: Option<&Layout>, tab: &mut Tab, commands: &mut Vec<Command>) {
        ui.horizontal_centered(|ui| {
            ui.label(RichText::new("XD75").font(theme::bold(20.0)));
            ui.add_space(10.0);
            ui.add_enabled_ui(layout.is_some(), |ui| {
                ui.spacing_mut().button_padding = vec2(14.0, 6.0);
                for (value, name) in [(Tab::Keys, "Keys"), (Tab::Lights, "Lights"), (Tab::Usb, "USB and flashing"), (Tab::Settings, "Settings")] {
                    ui.selectable_value(tab, value, RichText::new(name).font(theme::bold(14.0)));
                }
            });
            ui.add_space(10.0);
            for (name, enabled, command, keys) in [("Undo", !self.history.undo.is_empty(), Command::Undo, "Ctrl+Z"), ("Redo", !self.history.redo.is_empty(), Command::Redo, "Ctrl+Y")] {
                if ui.add_enabled(enabled, egui::Button::new(name)).on_hover_text(keys).clicked() {
                    commands.push(command);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button("More", |ui| {
                    ui.add_enabled_ui(layout.is_some(), |ui| {
                        if ui.button("Save firmware as .hex").clicked() {
                            commands.push(Command::Export);
                        }
                    });
                    if ui.button("Flash another .hex file").clicked() {
                        commands.push(Command::FlashFile);
                    }
                    if ui.button("Show the layout files").clicked() {
                        commands.push(Command::ShowFolder);
                    }
                });
                if ui.add_enabled(layout.is_some(), theme::primary("Flash keyboard").min_size(vec2(130.0, 32.0))).clicked() {
                    commands.push(Command::Flash);
                }
                ui.add_space(8.0);
                if let Some(entry) = self.current.map(|i| &self.library.entries[i]) {
                    let (text, color) = match (&entry.error, self.changed_at) {
                        (Some(_), _) => ("Not saved", theme::BAD),
                        (None, Some(_)) => ("Saving", theme::WEAK),
                        (None, None) => ("Saved", theme::WEAK),
                    };
                    ui.label(RichText::new(text).color(color)).on_hover_text(entry.path.display().to_string());
                }
            });
        });
    }

    fn sidebar(&mut self, ui: &mut Ui, layout: Option<&mut Layout>, commands: &mut Vec<Command>) {
        theme::caption(ui, "LAYOUTS");
        ui.spacing_mut().item_spacing.y = 3.0;
        ScrollArea::vertical().id_salt("layouts").max_height(ui.available_height() * 0.35).show(ui, |ui| {
            for (i, entry) in self.library.entries.iter().enumerate() {
                let (row, menu) = theme::list_row(ui, self.current == Some(i), None, &entry.layout.name, |_, _| {});
                if row.on_hover_text(entry.path.display().to_string()).clicked() && self.current != Some(i) {
                    commands.push(Command::Open(i));
                }
                egui::Popup::menu(&menu).show(|ui| {
                    for (name, command) in [("Rename", Command::Rename(i)), ("Duplicate", Command::Duplicate(i)), ("Delete", Command::Delete(i))] {
                        if ui.button(name).clicked() {
                            commands.push(command);
                        }
                    }
                });
            }
            for (path, error) in &self.library.broken {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                ui.colored_label(theme::BAD, format!("{name} has an error")).on_hover_text(error);
            }
        });
        if ui.button("+  New layout").clicked() {
            commands.push(Command::New);
        }

        let Some(layout) = layout else { return };
        ui.add_space(14.0);
        theme::caption(ui, "LAYERS");
        enum Change {
            Duplicate(usize),
            Swap(usize, usize),
            Remove(usize),
        }
        let mut change = None;
        let count = layout.layers.len();
        ScrollArea::vertical().id_salt("layers").max_height(ui.available_height() - 110.0).show(ui, |ui| {
            for (i, layer) in layout.layers.iter().enumerate() {
                let dots = |painter: &egui::Painter, right: egui::Pos2| {
                    // Two columns of three, like the LEDs in the list of colours.
                    for (led, color) in layer.colors.iter().enumerate() {
                        if let Some([r, g, b]) = color {
                            let at = right + vec2(-14.0 + 7.0 * (led % 3) as f32, if led < 3 { -4.0 } else { 4.0 });
                            painter.circle(at, 2.8, Color32::from_rgb(*r, *g, *b), Stroke::new(0.5, theme::LINE));
                        }
                    }
                };
                let (row, menu) = theme::list_row(ui, self.layer == i, Some(i.to_string()), &layer.name, dots);
                if row.double_clicked() {
                    self.dialog = Some(Dialog::RenameLayer { layer: i, name: layer.name.clone() });
                } else if row.clicked() {
                    self.layer = i;
                }
                if i == 0 {
                    row.on_hover_text("The base layer, which is always on");
                }
                egui::Popup::menu(&menu).show(|ui| {
                    if ui.button("Rename").clicked() {
                        self.dialog = Some(Dialog::RenameLayer { layer: i, name: layer.name.clone() });
                    }
                    for (name, enabled, what) in [
                        ("Duplicate", count < MAX_LAYERS, Change::Duplicate(i)),
                        ("Move up", i > 0, Change::Swap(i, i.wrapping_sub(1))),
                        ("Move down", i + 1 < count, Change::Swap(i, i + 1)),
                        ("Delete", count > 1, Change::Remove(i)),
                    ] {
                        if ui.add_enabled(enabled, egui::Button::new(name)).clicked() {
                            change = Some(what);
                        }
                    }
                });
            }
        });
        match change {
            Some(Change::Duplicate(i)) => {
                let name = format!("{} copy", layout.layers[i].name);
                self.layer = layout.add_layer(&name, Some(i)).unwrap_or(i);
            }
            Some(Change::Swap(a, b)) => {
                layout.swap_layers(a, b);
                self.layer = if self.layer == a { b } else if self.layer == b { a } else { self.layer };
            }
            Some(Change::Remove(i)) => {
                layout.remove_layer(i);
                if self.layer >= i {
                    self.layer = self.layer.saturating_sub(1);
                }
            }
            None => {}
        }
        if ui.add_enabled(layout.layers.len() < MAX_LAYERS, egui::Button::new("+  New layer")).on_hover_text("Starts transparent: every key comes from the layers below").clicked() {
            let name = (layout.layers.len()..).map(|n| format!("Layer {n}")).find(|n| layout.layers.iter().all(|l| l.name != *n)).unwrap_or_default();
            if let Some(i) = layout.add_layer(&name, None) {
                self.layer = i;
                self.dialog = Some(Dialog::RenameLayer { layer: i, name });
            }
        }
        ui.add_space(8.0);
        for warning in layout.warnings() {
            ui.add(egui::Label::new(RichText::new(warning).small().color(theme::WARN)).wrap());
        }
    }

    /// The keyboard with the title above it.
    fn board(&mut self, ui: &mut Ui, layout: &mut Layout, room_below: f32) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(&layout.layers[self.layer].name).font(theme::bold(18.0)));
            ui.label(RichText::new(if self.layer == 0 { "base layer".to_owned() } else { format!("layer {}, darker keys come from below", self.layer) }).color(theme::WEAK));
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                let combo = settings::language(ui, &mut layout.language);
                combo.on_hover_text("The keyboard language set in Windows, for what is drawn on the keys");
                ui.label(RichText::new("Keycaps").color(theme::WEAK));
            });
        });
        let max_height = ui.available_height() - room_below;
        let board = Board {
            layout,
            layer: self.layer,
            selected: self.selected.filter(|_| self.tab == Tab::Keys),
            locks: self.locks,
            clipboard: self.clipboard,
            leds: (self.tab == Tab::Lights).then_some(self.lights.leds),
        };
        let event = board.show(ui, max_height);
        let keys = &mut layout.layers[self.layer].keys;
        match event {
            Some(Event::Select(key)) => {
                self.selected = Some(key);
                self.tab = Tab::Keys;
            }
            Some(Event::Set(key, code)) => {
                keys[key] = code;
                self.selected = Some(key);
            }
            Some(Event::Swap(from, to)) => {
                keys.swap(from, to);
                self.selected = Some(to);
            }
            Some(Event::Copy(code)) => self.clipboard = Some(code),
            Some(Event::SelectLed(led)) => self.lights.leds[led] = !self.lights.leds[led],
            None => {}
        }
    }

    fn keys_tab(&mut self, ui: &mut Ui, layout: &mut Layout) {
        self.board(ui, layout, 250.0);
        let current = self.selected.map(|key| layout.layers[self.layer].keys[key]);
        Panel::right("inspector").exact_size(330.0).resizable(false).show_separator_line(false).frame(Frame::new().inner_margin(Margin { left: 14, ..Margin::ZERO })).show(ui, |ui| {
            ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match self.selected {
                Some(key) => {
                    if let Some(new) = picker::inspector(ui, &mut self.picker, layout, self.layer, key) {
                        layout.layers[self.layer].keys[key] = new;
                    }
                    ui.checkbox(&mut self.picker.advance, "Go to the next key after choosing one");
                    theme::hint(ui, "Drag keys to swap them, or drag one here from the list. Right-click a key for more.");
                }
                None => {
                    theme::hint(ui, "Click a key on the keyboard, then choose what it does in the list.");
                }
            });
        });
        CentralPanel::no_frame().show(ui, |ui| {
            if let Some(code) = picker::show(ui, &mut self.picker, layout, current)
                && let Some(key) = self.selected
            {
                layout.layers[self.layer].keys[key] = code;
                if self.picker.advance {
                    self.selected = Some((key + 1) % KEYS);
                }
            }
        });
        self.key_shortcuts(ui, layout);
        board::drag_ghost(ui.ctx(), layout, self.layer);
    }

    /// Arrow keys, Delete, copy and paste for the selected key.
    fn key_shortcuts(&mut self, ui: &Ui, layout: &mut Layout) {
        let Some(key) = self.selected else { return };
        if ui.memory(|m| m.focused().is_some()) || self.dialog.is_some() || self.flash.is_some() {
            return;
        }
        let code = &mut layout.layers[self.layer].keys[key];
        let (mut row, mut col) = (key / COLS, key % COLS);
        ui.input(|input| {
            for event in &input.events {
                match event {
                    egui::Event::Copy => self.clipboard = Some(*code),
                    egui::Event::Cut => {
                        self.clipboard = Some(*code);
                        *code = KC_NO;
                    }
                    // Windows only sends this when its clipboard holds text,
                    // so the keys are looked at too.
                    egui::Event::Paste(_) => *code = self.clipboard.unwrap_or(*code),
                    egui::Event::Key { key: Key::V, pressed: true, modifiers, .. } if modifiers.command => *code = self.clipboard.unwrap_or(*code),
                    egui::Event::Key { key, pressed: true, modifiers, .. } if modifiers.is_none() => match key {
                        Key::ArrowLeft => col = (col + COLS - 1) % COLS,
                        Key::ArrowRight => col = (col + 1) % COLS,
                        Key::ArrowUp => row = (row + ROWS - 1) % ROWS,
                        Key::ArrowDown => row = (row + 1) % ROWS,
                        Key::Delete => *code = if self.layer > 0 { KC_TRNS } else { KC_NO },
                        _ => {}
                    },
                    _ => {}
                }
            }
        });
        self.selected = Some(row * COLS + col);
    }

    fn run(&mut self, ctx: &Context, command: Command) {
        match command {
            Command::Open(i) => self.open(Some(i)),
            Command::New => self.dialog = Some(Dialog::New { name: String::new(), keyboard: crate::keyboard::KEYBOARDS[0].id, template: Template::Standard }),
            Command::Rename(i) => {
                if self.current != Some(i) {
                    self.open(Some(i));
                }
                self.dialog = Some(Dialog::RenameLayout { name: self.library.entries[i].layout.name.clone() });
            }
            Command::Duplicate(i) => {
                let mut copy = self.library.entries[i].layout.clone();
                let name = copy.name;
                copy.name = (1..)
                    .map(|n| if n == 1 { format!("{name} copy") } else { format!("{name} copy {n}") })
                    .find(|n| self.library.check_name(n, None).is_ok())
                    .unwrap_or_default();
                self.add(copy);
            }
            Command::Delete(i) => {
                if self.current != Some(i) {
                    self.open(Some(i));
                }
                self.dialog = Some(Dialog::DeleteLayout);
            }
            Command::ShowFolder => {
                if let Err(e) = std::process::Command::new("explorer.exe").arg(&self.library.dir).spawn() {
                    self.fail(format!("Could not open the folder: {e}"));
                }
            }
            Command::Undo | Command::Redo => {
                if let Some(i) = self.current {
                    self.history.step(&mut self.library.entries[i].layout, matches!(command, Command::Undo));
                }
            }
            Command::Flash => self.flash_layout(ctx),
            Command::FlashFile => self.flash_file(ctx),
            Command::Export => self.export(),
        }
    }

    fn add(&mut self, layout: Layout) {
        self.save_all();
        let index = self.library.add(layout);
        self.open(Some(index));
    }

    fn answer(&mut self, answer: Answer) {
        match answer {
            Answer::Create(layout) => self.add(*layout),
            Answer::RenameLayout(name) => {
                let Some(i) = self.current else { return };
                match self.library.rename(i, &name) {
                    Ok(new) => {
                        self.current = Some(new);
                        // Not something that undo can take back.
                        let name = &self.library.entries[new].layout.name;
                        for layout in [&mut self.history.settled, &mut self.seen].into_iter().flatten() {
                            layout.name.clone_from(name);
                        }
                    }
                    Err(e) => self.fail(e),
                }
            }
            Answer::RenameLayer(layer, name) => {
                if let Some(layer) = self.current.and_then(|i| self.library.entries[i].layout.layers.get_mut(layer)) {
                    layer.name = name;
                }
            }
            Answer::DeleteLayout => {
                let Some(i) = self.current else { return };
                match self.library.delete(i) {
                    Ok(()) => {
                        let last = self.library.entries.len().checked_sub(1);
                        self.open(last.map(|l| i.min(l)));
                    }
                    Err(e) => self.fail(e),
                }
            }
        }
    }

    fn backup_path(&self) -> PathBuf {
        self.library.dir.join("backups").join(format!("firmware {}.hex", seconds()))
    }

    fn flash_layout(&mut self, ctx: &Context) {
        let Some(entry) = self.current.map(|i| &mut self.library.entries[i]) else { return };
        entry.save();
        let layout = entry.layout.clone();
        match firmware::build(&layout, seconds()) {
            Ok(image) => {
                let plan = flash::Plan {
                    what: format!("\"{}\"", layout.name),
                    image,
                    flash: layout.flash.clone(),
                    backup: Some(self.backup_path()),
                    expect: Some((layout.usb.vendor_id, layout.usb.product_id)),
                    shortcut: flash::Shortcut::find(&layout),
                };
                self.flash = Some(flash::Dialog::start(ctx, plan, (self.new_backend)()));
            }
            Err(e) => self.fail(format!("Cannot flash this layout: {e}")),
        }
    }

    fn flash_file(&mut self, ctx: &Context) {
        let Some(path) = rfd::FileDialog::new().set_title("Choose firmware to flash").add_filter("Intel HEX firmware", &["hex"]).pick_file() else { return };
        let image = std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|text| firmware::from_hex(&text)).and_then(|image| firmware::check_image(&image).map(|()| image));
        match image {
            Ok(image) => {
                let layout = self.current.map(|i| &self.library.entries[i].layout);
                let plan = flash::Plan {
                    what: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                    image,
                    flash: layout.map(|l| l.flash.clone()).unwrap_or_default(),
                    backup: Some(self.backup_path()),
                    expect: None,
                    shortcut: layout.and_then(flash::Shortcut::find),
                };
                self.flash = Some(flash::Dialog::start(ctx, plan, (self.new_backend)()));
            }
            Err(e) => self.fail(format!("Cannot flash {}: {e}", path.display())),
        }
    }

    fn export(&mut self) {
        let Some(layout) = self.current.map(|i| self.library.entries[i].layout.clone()) else { return };
        let image = match firmware::build(&layout, seconds()) {
            Ok(image) => image,
            Err(e) => return self.fail(format!("Cannot build this layout: {e}")),
        };
        let name = format!("{}.hex", crate::storage::file_stem(&layout.name));
        let Some(path) = rfd::FileDialog::new().set_title("Save firmware").set_file_name(name).add_filter("Intel HEX firmware", &["hex"]).save_file() else { return };
        match std::fs::write(&path, firmware::to_hex(&image)) {
            Ok(()) => self.message = Some(Message { text: format!("Saved {}", path.display()), is_error: false }),
            Err(e) => self.fail(format!("Could not save {}: {e}", path.display())),
        }
    }

    fn message_bar(&mut self, ui: &mut Ui) {
        let save_error = self.current.and_then(|i| self.library.entries[i].error.clone());
        let is_save_error = self.message.is_none() && save_error.is_some();
        let Some((text, is_error)) = self.message.as_ref().map(|m| (m.text.clone(), m.is_error)).or(save_error.map(|e| (e, true))) else { return };
        let fill = if is_error { Color32::from_rgb(0x4A, 0x25, 0x28) } else { Color32::from_rgb(0x1E, 0x40, 0x31) };
        Panel::top("message").resizable(false).frame(Frame::new().fill(fill).inner_margin(Margin::symmetric(14, 8))).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(text);
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if is_save_error {
                        if ui.button("Try again").clicked() {
                            self.save_all();
                        }
                    } else if ui.button("Close").clicked() {
                        self.message = None;
                    }
                });
            });
        });
    }

    /// Notices edits, to save them soon and to make them undoable.
    fn track_changes(&mut self, ctx: &Context) {
        let Some(entry) = self.current.map(|i| &mut self.library.entries[i]) else { return };
        let now = ctx.input(|i| i.time);
        if self.seen.as_ref() != Some(&entry.layout) {
            if self.seen.is_some() {
                self.changed_at = Some(now);
            }
            self.seen = Some(entry.layout.clone());
        }
        // A drag or some typing is one change, not one per frame.
        let busy = ctx.input(|i| i.pointer.any_down()) || ctx.egui_wants_keyboard_input();
        if !busy {
            self.history.settle(&entry.layout);
        }
        if let Some(at) = self.changed_at {
            if now - at >= SAVE_DELAY {
                entry.save();
                self.changed_at = None;
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after_secs((SAVE_DELAY - (now - at)) as f32);
            }
        }
    }
}

fn seconds() -> u32 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_secs() as u32)
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(true)))) {
            self.refresh();
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.flash.as_ref().is_some_and(flash::Dialog::is_busy) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }

        let mut commands = Vec::new();
        if self.dialog.is_none() && self.flash.is_none() && !ctx.egui_wants_keyboard_input() {
            let shortcut = |modifiers, key| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(modifiers, key)));
            if shortcut(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || shortcut(Modifiers::COMMAND, Key::Y) {
                commands.push(Command::Redo);
            } else if shortcut(Modifiers::COMMAND, Key::Z) {
                commands.push(Command::Undo);
            }
        }

        // Edited as a copy, so that everything else stays available.
        let mut layout = self.current.map(|i| self.library.entries[i].layout.clone());
        if let Some(layout) = &layout {
            self.layer = self.layer.min(layout.layers.len() - 1);
        }
        let bar = Frame::new().fill(theme::PANEL).inner_margin(Margin::symmetric(16, 0));
        Panel::top("bar").exact_size(52.0).resizable(false).frame(bar).show(ui, |ui| {
            let mut tab = self.tab;
            self.top_bar(ui, layout.as_ref(), &mut tab, &mut commands);
            if tab != self.tab {
                self.tab = tab;
                self.locks = Locks::default();
            }
        });
        self.message_bar(ui);
        Panel::left("lists").exact_size(220.0).resizable(false).frame(Frame::new().fill(theme::PANEL).inner_margin(12)).show(ui, |ui| self.sidebar(ui, layout.as_mut(), &mut commands));
        CentralPanel::default().frame(Frame::new().fill(theme::BACKGROUND).inner_margin(Margin::symmetric(16, 12))).show(ui, |ui| match &mut layout {
            None => {
                ui.vertical_centered(|ui| {
                    ui.add_space(ui.available_height() * 0.25);
                    board::mini(ui, 360.0, &[], 0.0);
                    ui.add_space(16.0);
                    ui.heading("No layouts yet");
                    if ui.add(theme::primary("New layout")).clicked() {
                        commands.push(Command::New);
                    }
                });
            }
            Some(layout) => match self.tab {
                Tab::Keys => self.keys_tab(ui, layout),
                Tab::Lights => {
                    self.board(ui, layout, 340.0);
                    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| lights::show(ui, &mut self.lights, layout, self.layer, &mut self.locks));
                }
                Tab::Usb => settings::usb(ui, layout),
                Tab::Settings => settings::settings(ui, layout),
            },
        });
        if let (Some(i), Some(layout)) = (self.current, layout) {
            self.library.entries[i].layout = layout;
        }

        for command in commands {
            self.run(&ctx, command);
        }
        if let Some(mut dialog) = self.dialog.take() {
            let (open, answer) = dialog.show(&ctx, &self.library, self.current);
            if open {
                self.dialog = Some(dialog);
            }
            if let Some(answer) = answer {
                self.answer(answer);
            }
        }
        if let Some(dialog) = &mut self.flash
            && !dialog.show(&ctx, self.new_backend)
        {
            self.flash = None;
        }
        self.track_changes(&ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_all();
    }

    fn persist_egui_memory(&self) -> bool {
        false
    }
}
