//! The lower half of the Keys tab: the list of keys, and the selected key.

use super::board::{self, Look};
use super::theme::{self, WEAK};
use crate::keyboard::{self, COLS};
use crate::keycodes::{self, Action, Group, KC_NO, KC_TRNS, KEYS, Keycode, MOD_ALT, MOD_CTRL, MOD_GUI, MOD_RIGHT, MOD_SHIFT};
use crate::layout::Layout;
use eframe::egui::{self, ComboBox, RichText, ScrollArea, TextEdit, Ui, vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tab {
    Basic,
    Symbols,
    Navigation,
    Numpad,
    Modifiers,
    Layers,
    Media,
    Mouse,
    Lights,
    Keyboard,
    International,
}

const TABS: [(Tab, &str); 11] = [
    (Tab::Basic, "Letters"),
    (Tab::Symbols, "Symbols"),
    (Tab::Navigation, "Navigation, F keys"),
    (Tab::Numpad, "Numpad"),
    (Tab::Modifiers, "Modifiers"),
    (Tab::Layers, "Layers"),
    (Tab::Media, "Media"),
    (Tab::Mouse, "Mouse"),
    (Tab::Lights, "Underglow"),
    (Tab::Keyboard, "Keyboard"),
    (Tab::International, "International"),
];

pub struct State {
    tab: Tab,
    search: String,
    /// Selects the next key after one was assigned.
    pub advance: bool,
    /// Text in the code field, and the key it belongs to.
    code: String,
    code_for: Option<(usize, usize, Keycode)>,
    code_error: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        Self { tab: Tab::Basic, search: String::new(), advance: false, code: String::new(), code_for: None, code_error: None }
    }
}

const CAP: f32 = 46.0;

/// Shows the keys to choose from. Returns the one that was clicked.
pub fn show(ui: &mut Ui, state: &mut State, layout: &Layout, current: Option<Keycode>) -> Option<Keycode> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        ui.add(TextEdit::singleline(&mut state.search).hint_text("Search all keys").desired_width(130.0));
        for (tab, name) in TABS {
            if ui.selectable_label(state.tab == tab && state.search.is_empty(), name).clicked() {
                state.tab = tab;
                state.search.clear();
            }
        }
    });
    ui.add_space(4.0);
    ScrollArea::vertical().id_salt("keys").auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
        let mut caps = |ui: &mut Ui, codes: &[Keycode]| {
            ui.horizontal_wrapped(|ui| {
                for code in codes {
                    if board::key_button(ui, layout, *code, CAP, current == Some(*code)).clicked() {
                        picked = Some(*code);
                    }
                }
            });
        };
        let group = |wanted: &[Group]| KEYS.iter().filter(|k| wanted.contains(&k.group)).map(|k| k.code).collect::<Vec<_>>();
        let search = state.search.trim().to_lowercase();
        if !search.is_empty() {
            let found = find(layout, &search);
            if found.is_empty() {
                theme::hint(ui, "No key matches");
            }
            caps(ui, &found);
            return;
        }
        match state.tab {
            Tab::Basic => {
                caps(ui, &[KC_NO, KC_TRNS, 0x29, 0x2A, 0x28, 0x2B, 0x2C, 0x4C, 0x39]);
                caps(ui, &(0x1E..=0x27).collect::<Vec<_>>());
                caps(ui, &(0x04..=0x1D).collect::<Vec<_>>());
                let punctuation: Vec<Keycode> = group(&[Group::Punctuation]).into_iter().filter(|c| !matches!(c, 0x28..=0x2C)).collect();
                caps(ui, &punctuation);
            }
            Tab::Symbols => {
                theme::hint(ui, format!("Characters that need Shift or AltGr, with Windows set to {}. Each is one key press here.", layout.language.name()));
                caps(ui, &layout.language.symbols().into_iter().map(|(_, code)| code).collect::<Vec<_>>());
            }
            Tab::Navigation => {
                caps(ui, &group(&[Group::Navigation]));
                ui.add_space(6.0);
                caps(ui, &group(&[Group::Function]));
            }
            Tab::Numpad => caps(ui, &group(&[Group::Numpad])),
            Tab::Modifiers => {
                caps(ui, &group(&[Group::Modifier]));
                theme::hint(ui, "Only for the next key: tap one of these instead of holding it");
                caps(ui, &[MOD_SHIFT, MOD_CTRL, MOD_ALT, MOD_GUI, MOD_ALT | MOD_RIGHT].map(|m| Action::OneShotMod(m).encode()));
                theme::hint(ui, "Shortcuts. Select a key and use \"With modifiers\" at the right for others");
                let shortcut = |mods, key| Action::Modified { mods, key }.encode();
                caps(ui, &[
                    shortcut(MOD_CTRL, 0x1D), shortcut(MOD_CTRL, 0x1C), shortcut(MOD_CTRL, 0x1B), shortcut(MOD_CTRL, 0x06), shortcut(MOD_CTRL, 0x19),
                    shortcut(MOD_CTRL, 0x04), shortcut(MOD_CTRL, 0x16), shortcut(MOD_CTRL, 0x09), shortcut(MOD_ALT, 0x2B), shortcut(MOD_ALT, 0x3D),
                    shortcut(MOD_GUI, 0x0F), shortcut(MOD_GUI, 0x07), shortcut(MOD_GUI, 0x08), shortcut(MOD_GUI | MOD_SHIFT, 0x16), shortcut(MOD_CTRL | MOD_SHIFT, 0x29),
                ]);
            }
            Tab::Layers => {
                for (i, layer) in layout.layers.iter().enumerate() {
                    let l = i as u8;
                    let mut codes = vec![Action::Momentary(l), Action::Toggle(l), Action::To(l), Action::Default(l), Action::OneShotLayer(l), Action::TapToggle(l)];
                    codes.extend([MOD_CTRL, MOD_SHIFT, MOD_ALT].map(|mods| Action::LayerMod { layer: l, mods }));
                    ui.horizontal(|ui| {
                        let name = RichText::new(format!("{i}  {}", layer.name)).font(theme::bold(13.0)).color(WEAK);
                        theme::row_label(ui, name, egui::vec2(100.0, CAP));
                        caps(ui, &codes.into_iter().map(Action::encode).collect::<Vec<_>>());
                    });
                }
                theme::hint(ui, "Point at a key to see how it switches the layer.");
            }
            Tab::Media => caps(ui, &group(&[Group::Media])),
            Tab::Mouse => caps(ui, &group(&[Group::Mouse])),
            Tab::Lights => {
                caps(ui, &group(&[Group::Lights]));
                theme::hint(ui, "The keyboard remembers changes made with these keys until you flash it again.");
            }
            Tab::Keyboard => caps(ui, &group(&[Group::Keyboard])),
            Tab::International => caps(ui, &group(&[Group::International])),
        }
    });
    picked
}

fn find(layout: &Layout, search: &str) -> Vec<Keycode> {
    let symbols = layout.language.symbols().into_iter().map(|(_, code)| code);
    let layers = (0..layout.layers.len() as u8).flat_map(|l| [Action::Momentary(l), Action::Toggle(l), Action::To(l), Action::Default(l), Action::OneShotLayer(l), Action::TapToggle(l)]).map(Action::encode);
    let mut found: Vec<(u8, Keycode)> = KEYS
        .iter()
        .map(|k| k.code)
        .chain(symbols)
        .chain(layers)
        .filter_map(|code| {
            let layer_name = |l| layout.layer_name(l);
            let legend = keycodes::legend(code, layout.language, &layer_name);
            let label = legend.main.to_lowercase();
            let name = keycodes::format(code).to_lowercase();
            // The best matches first.
            let rank = if label == search || name == search || legend.shift == search || legend.altgr == search {
                0
            } else if label.starts_with(search) {
                1
            } else if label.contains(search) || name.contains(search) || keycodes::describe(code, layout.language, &layer_name).to_lowercase().contains(search) {
                2
            } else {
                return None;
            };
            Some((rank, code))
        })
        .collect();
    found.sort_by_key(|(rank, _)| *rank);
    found.into_iter().map(|(_, code)| code).collect()
}

/// Shows the selected key in detail. Returns what it is changed to.
pub fn inspector(ui: &mut Ui, state: &mut State, layout: &Layout, layer: usize, key: usize) -> Option<Keycode> {
    let code = layout.layers[layer].keys[key];
    let layer_name = |l| layout.layer_name(l);
    let mut new = None;

    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(64.0), egui::Sense::hover());
        let look = Look { cap: keyboard::cap(key), bump: keyboard::has_bump(key), crossed: code == KC_NO, ..Default::default() };
        board::keycap(ui.painter(), rect, &keycodes::legend(code, layout.language, &layer_name), look);
        ui.vertical(|ui| {
            ui.label(RichText::new(format!("Row {}, key {}", key / COLS + 1, key % COLS + 1)).font(theme::bold(15.0)));
            ui.add(egui::Label::new(RichText::new(keycodes::describe(code, layout.language, &layer_name)).color(WEAK)).wrap());
            if code == KC_TRNS && layer > 0 {
                let (from, below) = layout.resolve(board::active_layers(layer) & !(1 << layer), key);
                theme::hint(ui, format!("From {}: {}", layout.layers[from].name, keycodes::describe(below, layout.language, &layer_name)));
            }
        });
    });
    ui.add_space(4.0);

    let action = Action::decode(code);
    // Tap / hold has it further down.
    if let Some(layer) = action.layer().filter(|_| !matches!(action, Action::LayerTap { .. })) {
        ui.horizontal(|ui| {
            ui.label("Layer");
            if let Some(l) = layer_combo(ui, layout, layer) {
                new = Some(action.with_layer(l).encode());
            }
        });
    }
    match action {
        Action::OneShotMod(mods) => {
            if let Some(mods) = modifiers(ui, mods) {
                new = Some(Action::OneShotMod(mods).encode());
            }
        }
        Action::LayerMod { layer, mods } => {
            if let Some(mods) = modifiers(ui, mods) {
                new = Some(Action::LayerMod { layer, mods: mods & !MOD_RIGHT }.encode());
            }
        }
        _ => {}
    }
    if let Some(basic) = combinable(action) {
        let plain = Action::Plain(basic as Keycode);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let modified = matches!(action, Action::Modified { .. });
            let tap = matches!(action, Action::ModTap { .. } | Action::LayerTap { .. });
            if ui.selectable_label(!modified && !tap, "Just the key").clicked() {
                new = Some(plain.encode());
            }
            if ui.selectable_label(modified, "With modifiers").on_hover_text("Shortcuts such as Ctrl+C on one key").clicked() && !modified {
                new = Some(Action::Modified { mods: MOD_CTRL, key: basic }.encode());
            }
            if ui.selectable_label(tap, "Tap / hold").on_hover_text("One thing when tapped, a modifier or layer when held").clicked() && !tap {
                new = Some(Action::ModTap { mods: MOD_CTRL, key: basic }.encode());
            }
        });
        match action {
            Action::Modified { mods, key } => {
                if let Some(mods) = modifiers(ui, mods) {
                    new = Some(Action::Modified { mods, key }.encode());
                }
            }
            Action::ModTap { .. } | Action::LayerTap { .. } => {
                let holds_layer = matches!(action, Action::LayerTap { .. });
                ui.horizontal(|ui| {
                    ui.label("Hold for");
                    if ui.radio(!holds_layer, "modifiers").clicked() && holds_layer {
                        new = Some(Action::ModTap { mods: MOD_CTRL, key: basic }.encode());
                    }
                    if ui.radio(holds_layer, "a layer").clicked() && !holds_layer {
                        let other = (0..layout.layers.len()).find(|l| *l != layer && *l != 0).unwrap_or(0) as u8;
                        new = Some(Action::LayerTap { layer: other, key: basic }.encode());
                    }
                });
                if let Action::ModTap { mods, key } = action
                    && let Some(mods) = modifiers(ui, mods)
                {
                    new = Some(Action::ModTap { mods, key }.encode());
                }
                if let Action::LayerTap { layer, .. } = action {
                    ui.horizontal(|ui| {
                        ui.label("Layer");
                        if let Some(l) = layer_combo(ui, layout, layer) {
                            new = Some(action.with_layer(l).encode());
                        }
                    });
                }
            }
            _ => {}
        }
    }

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if layer > 0 && ui.add_enabled(code != KC_TRNS, egui::Button::new("Transparent")).on_hover_text("Use the key from the layer below (Del)").clicked() {
            new = Some(KC_TRNS);
        }
        if ui.add_enabled(code != KC_NO, egui::Button::new("Do nothing")).clicked() {
            new = Some(KC_NO);
        }
    });

    let shown = Some((layer, key, code));
    if state.code_for != shown {
        state.code = keycodes::format(code);
        state.code_for = shown;
        state.code_error = None;
    }
    ui.horizontal(|ui| {
        let label = ui.label("QMK code");
        let field = ui.add(TextEdit::singleline(&mut state.code).font(egui::TextStyle::Monospace).desired_width(ui.available_width())).labelled_by(label.id);
        if field.changed() {
            state.code_error = None;
        }
        if field.lost_focus() && state.code != keycodes::format(code) {
            match keycodes::parse(&state.code) {
                Ok(parsed) => new = Some(parsed),
                Err(e) => state.code_error = Some(e),
            }
        }
        field.on_hover_text("For anything that QMK calls by name, such as LT(1,KC_SPC). Press Enter to use it");
    });
    if let Some(error) = &state.code_error {
        ui.colored_label(theme::BAD, error);
    }
    new.filter(|n| *n != code)
}

/// The key that modifiers or a hold action can be added to.
fn combinable(action: Action) -> Option<u8> {
    match action {
        Action::Plain(code @ 4..=0xFF) => {
            let group = keycodes::key(code)?.group;
            matches!(group, Group::Letter | Group::Punctuation | Group::Function | Group::Navigation | Group::Numpad | Group::International).then_some(code as u8)
        }
        Action::Modified { key, .. } | Action::ModTap { key, .. } | Action::LayerTap { key, .. } => Some(key),
        _ => None,
    }
}

fn layer_combo(ui: &mut Ui, layout: &Layout, current: u8) -> Option<u8> {
    let mut chosen = current;
    ComboBox::from_id_salt("target layer").selected_text(layout.layer_name(current)).show_ui(ui, |ui| {
        for l in 0..layout.layers.len() as u8 {
            ui.selectable_value(&mut chosen, l, format!("{l}  {}", layout.layer_name(l)));
        }
    });
    (chosen != current).then_some(chosen)
}

fn modifiers(ui: &mut Ui, mods: u8) -> Option<u8> {
    let mut new = mods;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (bit, name) in [(MOD_CTRL, "Ctrl"), (MOD_SHIFT, "Shift"), (MOD_ALT, "Alt"), (MOD_GUI, "Win")] {
            if ui.selectable_label(mods & bit != 0, name).clicked() {
                new ^= bit;
            }
        }
        ui.separator();
        if ui.selectable_label(mods & MOD_RIGHT != 0, "Right-hand").on_hover_text("Right Alt is AltGr").clicked() {
            new ^= MOD_RIGHT;
        }
    });
    // At least one has to stay.
    (new != mods && new & 0x0F != 0).then_some(new)
}
