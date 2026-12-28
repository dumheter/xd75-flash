//! Draws the keyboard, and lets keys be selected, swapped and changed on it.

use super::effects::{self, Locks};
use super::theme::{self, ACCENT, mix};
use crate::keyboard::{self, COLS, Cap, KEYS, ROWS};
use crate::keycodes::{self, Action, Group, KC_NO, KC_TRNS, Keycode, Legend};
use crate::layout::{Layout, Rgb};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, Galley, Mesh, Order, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, WidgetInfo, Role, epaint, pos2, vec2,
};
use std::sync::Arc;

const BAMBOO: Color32 = Color32::from_rgb(0xC8, 0x96, 0x58);
const BAMBOO_DARK: Color32 = Color32::from_rgb(0x8A, 0x5C, 0x2A);
const BAMBOO_LIGHT: Color32 = Color32::from_rgb(0xE6, 0xBE, 0x84);
const PLATE: Color32 = Color32::from_rgb(0x17, 0x13, 0x10);
/// Shadows on the caps, which are warm like the light on them.
const SHADE: Color32 = Color32::from_rgb(0x3E, 0x2C, 0x1A);
const INK: Color32 = Color32::from_rgb(0x2A, 0x25, 0x22);
const NOTE_INK: Color32 = Color32::from_rgb(0xA8, 0x4A, 0x2C);

/// Around the keys, in key widths: room for the glow, and the case.
const GLOW: f32 = 0.62;
const BEZEL: f32 = 0.34;

/// A key that is dragged, from the keyboard or from the list of keys.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Drag {
    Key(usize),
    Code(Keycode),
}

pub enum Event {
    Select(usize),
    Set(usize, Keycode),
    Swap(usize, usize),
    Copy(Keycode),
    SelectLed(usize),
}

pub struct Board<'a> {
    pub layout: &'a Layout,
    pub layer: usize,
    pub selected: Option<usize>,
    pub locks: Locks,
    pub clipboard: Option<Keycode>,
    /// Shows handles for the RGB LEDs, with the selected ones marked.
    pub leds: Option<[bool; keyboard::RGB_LEDS]>,
}

/// The base layer, and the shown one on top of it.
pub fn active_layers(layer: usize) -> u16 {
    1 | 1 << layer
}

impl Board<'_> {
    pub fn show(&self, ui: &mut Ui, max_height: f32) -> Option<Event> {
        let around = 2.0 * (GLOW + BEZEL);
        let unit = (ui.available_width() / (COLS as f32 + around)).min(max_height / (ROWS as f32 + around)).max(30.0).floor();
        let size = vec2(ui.available_width(), unit * (ROWS as f32 + around));
        let (area, _) = ui.allocate_exact_size(size, Sense::hover());
        let keys = Rect::from_center_size(area.center(), unit * vec2(COLS as f32, ROWS as f32));
        let case = keys.expand(unit * BEZEL);
        let active = active_layers(self.layer);
        let time = ui.input(|i| i.time);
        let painter = ui.painter_at(area.expand(unit * 0.2)).clone();
        let mut event = None;

        let colors = effects::leds(self.layout, active, self.locks, time);
        let spots = led_positions(case);
        for (at, color) in spots.iter().zip(colors) {
            glow(&painter, *at, unit * vec2(3.0, 0.95), color, 0.95);
        }
        self.case(&painter, case, keys, unit);
        let plate = painter.with_clip_rect(keys.expand(unit * 0.06));
        for (at, color) in spots.iter().zip(colors) {
            glow(&plate, *at, unit * vec2(3.4, 3.4), color, 0.45);
        }
        self.indicators(ui, &painter, case, keys, unit, active);

        for key in 0..KEYS {
            event = self.key(ui, &painter, keys, unit, key, active).or(event);
        }
        if let Some(chosen) = self.leds {
            for (i, at) in spots.iter().enumerate() {
                let rect = Rect::from_center_size(*at, egui::Vec2::splat((unit * 0.42).max(18.0)));
                let response = ui.interact(rect, ui.scope_id().with(("led", i)), Sense::click());
                response.widget_info(|| WidgetInfo::selected(Role::Button, true, chosen[i], format!("LED {}", i + 1)));
                let edge = if chosen[i] || response.hovered() { ACCENT } else { theme::WEAK };
                let [r, g, b] = colors[i];
                painter.circle(rect.center(), rect.width() / 2.0, Color32::from_rgb(r, g, b), Stroke::new(if chosen[i] { 3.0 } else { 1.5 }, edge));
                let ink = if r as u32 * 3 + g as u32 * 6 + b as u32 > 1300 { Color32::BLACK } else { Color32::WHITE };
                painter.text(rect.center(), Align2::CENTER_CENTER, i + 1, theme::bold(12.0), ink);
                if response.clicked() {
                    event = Some(Event::SelectLed(i));
                }
            }
        }
        if effects::is_animated(&self.layout.underglow) {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
        }
        event
    }

    fn case(&self, painter: &Painter, case: Rect, keys: Rect, unit: f32) {
        let round = CornerRadius::same((unit * 0.2) as u8);
        painter.add(epaint::Shadow { offset: [0, 6], blur: 24, spread: 0, color: Color32::from_black_alpha(120) }.as_shape(case, round));
        bamboo(painter, case, unit * 0.2);
        let hole = keys.expand(unit * 0.06);
        painter.rect(hole, unit * 0.08, PLATE, Stroke::new((unit * 0.03).max(1.0), BAMBOO_DARK), StrokeKind::Outside);
    }

    fn indicators(&self, ui: &Ui, painter: &Painter, case: Rect, keys: Rect, unit: f32, active: u16) {
        let on = effects::indicators(self.layout, active, self.locks);
        let y = (case.top() + keys.top()) / 2.0;
        // The order of the firmware is caps, left, middle, backlight.
        for (i, x) in [(1, 0.5), (2, COLS as f32 / 2.0), (0, COLS as f32 - 0.5)] {
            let at = pos2(keys.left() + unit * x, y);
            if on[i] {
                glow(painter, at, unit * vec2(0.35, 0.35), [190, 225, 255], 0.9);
            }
            let fill = if on[i] { Color32::from_rgb(0xEE, 0xF7, 0xFF) } else { Color32::from_rgb(0x4A, 0x33, 0x1A) };
            painter.circle_filled(at, unit * 0.055, fill);
            let (name, _) = keyboard::INDICATOR_NAMES[i];
            ui.interact(Rect::from_center_size(at, egui::Vec2::splat(unit * 0.3)), ui.scope_id().with(("light", i)), Sense::hover())
                .on_hover_text(format!("{name}: {}", if on[i] { "on" } else { "off" }));
        }
        if on[3] {
            for key in 0..KEYS {
                glow(&painter.with_clip_rect(keys), cell(keys, unit, key).center(), unit * vec2(0.85, 0.85), [210, 230, 255], 0.55);
            }
        }
    }

    fn key(&self, ui: &Ui, painter: &Painter, keys: Rect, unit: f32, key: usize, active: u16) -> Option<Event> {
        let rect = cell(keys, unit, key);
        let (row, col) = (key / COLS, key % COLS);
        let layer_name = |l| self.layout.layer_name(l);
        let own = self.layout.layers[self.layer].keys[key];
        let (from, code) = self.layout.resolve(active, key);
        let inherited = own == KC_TRNS && self.layer > 0;
        let legend = if inherited && code == KC_TRNS { Legend::default() } else { keycodes::legend(code, self.layout.language, &layer_name) };

        let response = ui.interact(rect, ui.scope_id().with(("key", key)), Sense::click_and_drag());
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, self.selected == Some(key), format!("Key {} in row {}: {}", col + 1, row + 1, keycodes::format(own))));
        let mut event = response.clicked().then_some(Event::Select(key));
        response.dnd_set_drag_payload(Drag::Key(key));
        let mut target = false;
        if let Some(drag) = response.dnd_release_payload::<Drag>() {
            event = match *drag {
                Drag::Key(other) if other != key => Some(Event::Swap(other, key)),
                Drag::Key(_) => event,
                Drag::Code(code) => Some(Event::Set(key, code)),
            };
        } else if response.dnd_hover_payload::<Drag>().is_some() {
            target = true;
        }

        let look = Look {
            cap: keyboard::cap(key),
            bump: keyboard::has_bump(key),
            faded: inherited,
            crossed: own == KC_NO && self.layer > 0,
            hovered: response.hovered() && !response.dragged(),
            pressed: response.is_pointer_button_down_on(),
            selected: self.selected == Some(key) || target,
        };
        keycap(painter, rect, &legend, look);

        response.context_menu(|ui| {
            let mut item = |ui: &mut Ui, enabled: bool, text: &str, new: Event| {
                if ui.add_enabled(enabled, egui::Button::new(text)).clicked() {
                    event = Some(new);
                    ui.close();
                }
            };
            item(ui, true, "Copy", Event::Copy(own));
            item(ui, self.clipboard.is_some(), "Paste", Event::Set(key, self.clipboard.unwrap_or(KC_NO)));
            ui.separator();
            if self.layer > 0 {
                item(ui, own != KC_TRNS, "Use the key from the layer below", Event::Set(key, KC_TRNS));
            }
            item(ui, own != KC_NO, "Do nothing", Event::Set(key, KC_NO));
        });
        if !response.context_menu_opened() {
            response.on_hover_ui(|ui| {
                ui.strong(keycodes::describe(code, self.layout.language, &layer_name));
                if inherited {
                    ui.label(format!("Transparent here, so the key from layer {} is used", self.layout.layers[from].name));
                }
                theme::hint(ui, keycodes::format(own));
            });
        }
        event
    }
}

fn cell(keys: Rect, unit: f32, key: usize) -> Rect {
    let at = vec2((key % COLS) as f32, (key / COLS) as f32) * unit;
    Rect::from_min_size(keys.min + at, egui::Vec2::splat(unit))
}

/// A plank with its grain along the keyboard.
fn bamboo(painter: &Painter, rect: Rect, round: f32) {
    painter.rect_filled(rect, round, BAMBOO);
    let lines = (rect.height() / 2.0) as usize;
    for i in 0..lines {
        let y = rect.top() + (i as f32 + 0.5) * rect.height() / lines as f32;
        // The rounded corners cut the lines short.
        let into = (round - (y - rect.top()).min(rect.bottom() - y)).max(0.0);
        let x = round - (round * round - into * into).max(0.0).sqrt() + 1.0;
        // Looks random, but stays the same from frame to frame.
        let tone = ((i * i * 37 + i * 101) % 97) as f32 / 97.0;
        let color = if tone < 0.5 { mix(BAMBOO, BAMBOO_DARK, (0.5 - tone) * 0.6) } else { mix(BAMBOO, BAMBOO_LIGHT, (tone - 0.5) * 0.9) };
        painter.hline(rect.left() + x..=rect.right() - x, y, Stroke::new(1.2, color));
    }
    painter.rect_stroke(rect, round, Stroke::new(1.0, BAMBOO_DARK), StrokeKind::Inside);
}

/// The LEDs shine out from under the case. Where exactly is not known, so they
/// are spread evenly: three along the top, then three back along the bottom.
fn led_positions(case: Rect) -> [Pos2; keyboard::RGB_LEDS] {
    let x = |t: f32| egui::lerp(case.left()..=case.right(), t);
    std::array::from_fn(|i| if i < 3 { pos2(x([0.14, 0.5, 0.86][i]), case.top()) } else { pos2(x([0.86, 0.5, 0.14][i - 3]), case.bottom()) })
}

/// A soft light in the shape of an ellipse.
fn glow(painter: &Painter, center: Pos2, radius: egui::Vec2, [r, g, b]: Rgb, strength: f32) {
    let peak = r.max(g).max(b);
    if peak == 0 {
        return;
    }
    // Low values are dimmer light, not a darker paint. The curve keeps them
    // visible, as they are on the keyboard.
    let alpha = strength * (peak as f32 / 255.0).powf(0.6);
    let full = |v: u8| (v as u32 * 255 / peak as u32) as u8;
    let color = |a: f32| Color32::from_rgba_unmultiplied(full(r), full(g), full(b), (a * 255.0) as u8);
    const RINGS: usize = 10;
    const SIDES: usize = 40;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, color(alpha));
    for ring in 1..=RINGS {
        let t = ring as f32 / RINGS as f32;
        let faded = color(alpha * (1.0 - t).powi(2) * (1.0 + 2.0 * t));
        for side in 0..SIDES {
            let angle = side as f32 / SIDES as f32 * std::f32::consts::TAU;
            mesh.colored_vertex(center + radius * t * egui::Vec2::angled(angle), faded);
        }
    }
    let vertex = |ring: usize, side: usize| (1 + (ring - 1) * SIDES + side % SIDES) as u32;
    for side in 0..SIDES {
        mesh.add_triangle(0, vertex(1, side), vertex(1, side + 1));
        for ring in 1..RINGS {
            mesh.add_triangle(vertex(ring, side), vertex(ring + 1, side), vertex(ring + 1, side + 1));
            mesh.add_triangle(vertex(ring, side), vertex(ring + 1, side + 1), vertex(ring, side + 1));
        }
    }
    painter.add(Shape::mesh(mesh));
}

#[derive(Clone, Copy, Default)]
pub struct Look {
    pub cap: Cap,
    pub bump: bool,
    pub faded: bool,
    pub crossed: bool,
    pub hovered: bool,
    pub pressed: bool,
    pub selected: bool,
}

fn cap_color(cap: Cap) -> Color32 {
    match cap {
        Cap::Cream => Color32::from_rgb(0xE6, 0xDB, 0xC1),
        Cap::Gray => Color32::from_rgb(0xB1, 0xB0, 0xAF),
        Cap::Orange => Color32::from_rgb(0xF0, 0xA2, 0x44),
        Cap::Coral => Color32::from_rgb(0xDC, 0x77, 0x61),
        Cap::Mint => Color32::from_rgb(0xBD, 0xD2, 0xBB),
    }
}

/// The cap for a key in the list, which has no place on the keyboard.
fn cap_for(code: Keycode) -> Cap {
    if Action::decode(code).layer().is_some() {
        return Cap::Coral;
    }
    match keycodes::key(code) {
        // Enter, Escape, Backspace, Tab and Space are in with the punctuation.
        Some(k) if matches!(k.group, Group::Letter | Group::Punctuation) && !matches!(code, 0x28..=0x2C) => Cap::Cream,
        _ => Cap::Gray,
    }
}

/// Draws a keycap seen from above: the skirt, and the top face with the legend.
pub fn keycap(painter: &Painter, cell: Rect, legend: &Legend, look: Look) {
    let unit = cell.height();
    let mut cap = cap_color(look.cap);
    let (mut ink, mut note_ink) = (INK, if look.cap == Cap::Cream { NOTE_INK } else { INK });
    if look.faded {
        cap = mix(cap, PLATE, 0.76);
        ink = mix(cap_color(Cap::Cream), cap, 0.4);
        note_ink = mix(ACCENT, cap, 0.3);
    }
    if look.hovered {
        cap = mix(cap, Color32::WHITE, if look.faded { 0.12 } else { 0.35 });
    }
    let outer = cell.shrink(unit * 0.022);
    let round = unit * 0.1;
    painter.rect_filled(outer, round, mix(cap, SHADE, 0.3));
    let push = if look.pressed { unit * 0.02 } else { 0.0 };
    let face = Rect::from_min_max(outer.min + vec2(unit * 0.1, unit * 0.045 + push), outer.max - vec2(unit * 0.1, unit * 0.17 - push));
    // Light falls from above: the upper side of the skirt is bright, the lower dark.
    let cut = round * 0.3;
    let inset = round * 0.5;
    let side = |y: f32, dy: f32, face_y: f32, shade: Color32| {
        let points = vec![
            pos2(outer.left() + cut, y + dy * cut),
            pos2(outer.left() + round, y),
            pos2(outer.right() - round, y),
            pos2(outer.right() - cut, y + dy * cut),
            pos2(face.right() - inset, face_y),
            pos2(face.left() + inset, face_y),
        ];
        painter.add(Shape::convex_polygon(points, shade, Stroke::NONE));
    };
    side(outer.top(), 1.0, face.top() + inset, mix(cap, SHADE, 0.12));
    side(outer.bottom(), -1.0, face.bottom() - inset, mix(cap, SHADE, 0.48));
    painter.rect_filled(face, round * 1.3, mix(cap, Color32::WHITE, if look.faded { 0.04 } else { 0.28 }));
    painter.rect_filled(face.shrink(unit * 0.02), round * 1.2, cap);

    if look.bump {
        let at = face.center() + vec2(0.0, unit * 0.06);
        painter.circle_filled(at + vec2(0.0, unit * 0.012), unit * 0.085, mix(cap, SHADE, 0.22));
        painter.circle_filled(at, unit * 0.078, mix(cap, Color32::WHITE, if look.faded { 0.08 } else { 0.3 }));
    }
    draw_legend(painter, face.shrink2(vec2(unit * 0.075, unit * 0.035)), legend, ink, note_ink);
    if look.crossed {
        let r = unit * 0.08;
        let stroke = Stroke::new(unit * 0.028, mix(ink, cap, 0.55));
        for d in [vec2(r, r), vec2(r, -r)] {
            painter.line_segment([face.center() - d, face.center() + d], stroke);
        }
    }
    if look.selected {
        // The dark line keeps the ring apart from an orange cap.
        let width = (unit * 0.05).max(2.0);
        painter.rect_stroke(outer.shrink(width * 0.75), round, Stroke::new(width * 0.5, PLATE), StrokeKind::Middle);
        painter.rect_stroke(outer, round, Stroke::new(width, ACCENT), StrokeKind::Middle);
    }
}

/// The text as keycaps have it: small letters, and names for the arrows.
fn printed(legend: &Legend) -> String {
    match legend.main.as_str() {
        "←" => "left".to_owned(),
        "↑" => "up".to_owned(),
        "→" => "right".to_owned(),
        "↓" => "down".to_owned(),
        "Bksp" => "bspc".to_owned(),
        // With a note, this can be the name of a layer.
        "Win" if legend.note.is_empty() => "meta".to_owned(),
        "R Win" if legend.note.is_empty() => "r meta".to_owned(),
        other => other.to_lowercase(),
    }
}

/// Everything starts at the left edge, from the top.
fn draw_legend(painter: &Painter, face: Rect, legend: &Legend, ink: Color32, note_ink: Color32) {
    let (w, h) = (face.width(), face.height());
    let main = printed(legend);
    let is_symbol = main.chars().count() == 1;
    let put = |text: &str, top: f32, height: f32, size: f32, color: Color32| {
        if let Some(galley) = fit(painter, text, w, h * height, h * size, color) {
            painter.galley(pos2(face.left(), face.top() + h * top), galley, color);
        }
    };
    if !legend.note.is_empty() {
        put(&main, 0.0, 0.66, if is_symbol { 0.48 } else { 0.36 }, ink);
        if let Some(galley) = fit(painter, &legend.note.to_lowercase(), w, h * 0.36, h * 0.32, note_ink) {
            painter.galley(pos2(face.left(), face.bottom() - galley.size().y), galley, note_ink);
        }
    } else if !legend.shift.is_empty() {
        put(legend.shift, 0.0, 0.5, 0.41, ink);
        put(&main, 0.49, 0.5, 0.41, ink);
        if let Some(galley) = fit(painter, legend.altgr, w, h * 0.5, h * 0.34, note_ink) {
            painter.galley(pos2(face.right() - galley.size().x, face.top() + h * 0.53), galley, note_ink);
        }
    } else {
        put(&main, 0.0, 1.0, if is_symbol { 0.54 } else { 0.38 }, ink);
    }
}

/// Lays out text as large as fits, on more lines if that helps.
fn fit(painter: &Painter, text: &str, width: f32, height: f32, size: f32, color: Color32) -> Option<Arc<Galley>> {
    if text.is_empty() {
        return None;
    }
    let lay = |text: &str, size: f32| {
        painter.layout_no_wrap(text.to_owned(), theme::keycap(size), color)
    };
    let fits = |g: &Galley| g.size().x <= width && g.size().y <= height * 1.12;
    let mut size = size;
    let broken = text.replace(' ', "\n");
    loop {
        for text in [text, &broken] {
            let galley = lay(text, size);
            if fits(&galley) || size < 6.0 {
                return Some(galley);
            }
        }
        size *= 0.92;
    }
}

/// A keycap button for the list of keys. Can be dragged onto the keyboard.
pub fn key_button(ui: &mut Ui, layout: &Layout, code: Keycode, size: f32, selected: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(size), Sense::click_and_drag());
    let layer_name = |l| layout.layer_name(l);
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, keycodes::format(code)));
    if ui.is_rect_visible(rect) {
        let look = Look {
            cap: cap_for(code),
            crossed: code == KC_NO,
            hovered: response.hovered(),
            pressed: response.is_pointer_button_down_on(),
            selected: selected || response.has_focus(),
            ..Default::default()
        };
        keycap(ui.painter(), rect, &keycodes::legend(code, layout.language, &layer_name), look);
    }
    response.dnd_set_drag_payload(Drag::Code(code));
    if response.dragged() {
        return response;
    }
    response.on_hover_ui(|ui| {
        ui.strong(keycodes::describe(code, layout.language, &layer_name));
        theme::hint(ui, keycodes::format(code));
    })
}

/// Shows the dragged key under the pointer.
pub fn drag_ghost(ctx: &egui::Context, layout: &Layout, layer: usize) {
    let (Some(drag), Some(pointer)) = (egui::DragAndDrop::payload::<Drag>(ctx), ctx.pointer_hover_pos()) else { return };
    let (code, cap) = match *drag {
        Drag::Key(key) => (layout.resolve(active_layers(layer), key).1, keyboard::cap(key)),
        Drag::Code(code) => (code, cap_for(code)),
    };
    let painter = ctx.layer_painter(egui::LayerId::new(Order::Tooltip, egui::Id::unique("dragged key")));
    let rect = Rect::from_center_size(pointer, egui::Vec2::splat(56.0));
    painter.add(epaint::Shadow { offset: [0, 4], blur: 14, spread: 0, color: Color32::from_black_alpha(140) }.as_shape(rect, 6.0));
    keycap(&painter, rect, &keycodes::legend(code, layout.language, &|l| layout.layer_name(l)), Look { cap, selected: true, ..Default::default() });
    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
}

/// A small keyboard without legends. `marked` keys stand out, as much as `strength`.
pub fn mini(ui: &mut Ui, width: f32, marked: &[usize], strength: f32) -> Response {
    let unit = width / (COLS as f32 + 2.0 * BEZEL);
    let (rect, response) = ui.allocate_exact_size(vec2(width, unit * (ROWS as f32 + 2.0 * BEZEL)), Sense::hover());
    let painter = ui.painter();
    bamboo(painter, rect, unit * 0.3);
    let keys = rect.shrink(unit * BEZEL);
    painter.rect_filled(keys, 0.0, PLATE);
    for key in 0..KEYS {
        let cap = cell(keys, unit, key).shrink(unit * 0.06);
        let color = cap_color(keyboard::cap(key));
        let color = if marked.is_empty() { color } else { mix(color, PLATE, 0.6) };
        painter.rect_filled(cap, unit * 0.14, color);
        if marked.contains(&key) {
            painter.rect_filled(cap, unit * 0.14, mix(color, theme::WARN, 0.35 + 0.65 * strength));
        }
    }
    response
}
