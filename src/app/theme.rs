//! Colours, fonts and small widgets shared by the whole window.

use eframe::egui::{
    self, Align2, Button, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, FontTweak, Frame, Margin, Response, RichText, Sense, Stroke, TextStyle, Ui, Vec2, WidgetInfo,
    Role, epaint::text::VariationCoords, vec2,
};
use std::sync::Arc;

pub const BACKGROUND: Color32 = Color32::from_rgb(0x16, 0x13, 0x11);
pub const PANEL: Color32 = Color32::from_rgb(0x1D, 0x19, 0x16);
pub const CARD: Color32 = Color32::from_rgb(0x25, 0x20, 0x1C);
pub const RAISED: Color32 = Color32::from_rgb(0x33, 0x2C, 0x26);
pub const LINE: Color32 = Color32::from_rgb(0x40, 0x37, 0x2F);
pub const TEXT: Color32 = Color32::from_rgb(0xF0, 0xE8, 0xDB);
pub const WEAK: Color32 = Color32::from_rgb(0xB5, 0xA7, 0x94);
pub const ACCENT: Color32 = Color32::from_rgb(0xF2, 0xA3, 0x48);
pub const ACCENT_DARK: Color32 = Color32::from_rgb(0xA3, 0x5A, 0x17);
pub const GOOD: Color32 = Color32::from_rgb(0x55, 0xC5, 0x8A);
pub const WARN: Color32 = Color32::from_rgb(0xEB, 0xCB, 0x55);
pub const BAD: Color32 = Color32::from_rgb(0xF2, 0x6D, 0x6D);

const BOLD: &str = "bold";
const KEYCAP: &str = "keycap";

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD.into()))
}

/// Narrow, like the print on the keycaps.
pub fn keycap(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(KEYCAP.into()))
}

pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn install(ctx: &Context) {
    ctx.set_fonts(fonts());
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Small, regular(12.0)),
            (TextStyle::Body, regular(14.0)),
            (TextStyle::Button, regular(14.0)),
            (TextStyle::Heading, bold(18.0)),
            (TextStyle::Monospace, FontId::monospace(13.0)),
        ]
        .into();
        style.spacing.item_spacing = vec2(8.0, 7.0);
        style.spacing.button_padding = vec2(10.0, 5.0);
        style.spacing.interact_size.y = 26.0;
        style.spacing.slider_width = 150.0;
        style.spacing.window_margin = Margin::same(18);
        style.spacing.tooltip_width = 340.0;
        style.interaction.selectable_labels = false;

        let v = &mut style.visuals;
        v.panel_fill = PANEL;
        v.window_fill = CARD;
        v.window_stroke = Stroke::new(1.0, LINE);
        v.window_corner_radius = CornerRadius::same(12);
        v.menu_corner_radius = CornerRadius::same(8);
        v.extreme_bg_color = BACKGROUND;
        v.text_edit_bg_color = Some(Color32::from_rgb(0x0F, 0x0D, 0x0B));
        v.faint_bg_color = CARD;
        v.weak_text_color = Some(WEAK);
        v.hyperlink_color = ACCENT;
        v.warn_fg_color = WARN;
        v.error_fg_color = BAD;
        v.selection.bg_fill = ACCENT_DARK;
        v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        v.slider_trailing_fill = true;
        let w = &mut v.widgets;
        w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        w.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        for (state, fill, line) in [
            (&mut w.inactive, RAISED, Color32::from_rgb(0x4A, 0x40, 0x37)),
            (&mut w.hovered, Color32::from_rgb(0x40, 0x37, 0x2F), Color32::from_rgb(0x66, 0x59, 0x4C)),
            (&mut w.active, Color32::from_rgb(0x4B, 0x40, 0x37), ACCENT),
            (&mut w.open, Color32::from_rgb(0x40, 0x37, 0x2F), LINE),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::new(1.0, line);
            state.fg_stroke = Stroke::new(1.0, TEXT);
            state.corner_radius = CornerRadius::same(6);
            state.expansion = 0.0;
        }
        // Empty checkboxes and slider rails.
        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(0x5A, 0x4E, 0x43);
    });
}

/// Windows' own fonts, with egui's as a fallback on machines that lack them.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let dir = std::env::var_os("WINDIR").map_or_else(|| "C:\\Windows".into(), std::path::PathBuf::from).join("Fonts");
    let mut load_as = |file: &str, tweak: FontTweak| {
        let data = std::fs::read(dir.join(file)).ok()?;
        fonts.font_data.insert(file.to_owned(), Arc::new(FontData::from_owned(data).tweak(tweak)));
        Some(file.to_owned())
    };
    let coords = VariationCoords::new([(b"wdth", 75.0), (b"wght", 600.0)]);
    let narrow = load_as("bahnschrift.ttf", FontTweak { coords, ..Default::default() });
    let mut load = |file: &str| load_as(file, FontTweak::default());
    let text = load("segoeui.ttf");
    let semibold = load("seguisb.ttf");
    // Symbols, then the Japanese and Korean key names.
    let others: Vec<String> = ["seguisym.ttf", "YuGothM.ttc", "malgun.ttf"].into_iter().filter_map(load).collect();
    let defaults = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let family = |first: Option<String>| first.into_iter().chain(others.iter().cloned()).chain(defaults.iter().cloned()).collect::<Vec<_>>();
    fonts.families.insert(FontFamily::Proportional, family(text.clone()));
    fonts.families.insert(FontFamily::Name(BOLD.into()), family(semibold.clone().or(text)));
    let keycap = narrow.into_iter().chain(family(semibold)).collect();
    fonts.families.insert(FontFamily::Name(KEYCAP.into()), keycap);
    fonts
}

/// Mixes two colours. `t` 0 gives `a`, 1 gives `b`.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t)
}

pub fn card<R>(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(10)
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Columns stretch text to the full width without this.
            ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
                ui.label(RichText::new(title).font(bold(15.0)));
                ui.add_space(2.0);
                add(ui)
            })
            .inner
        })
        .inner
}

pub fn modal(ctx: &egui::Context, id: &str) -> egui::Modal {
    egui::Modal::new(egui::Id::unique(id)).frame(Frame::popup(&ctx.global_style()).inner_margin(Margin::same(20)).corner_radius(12))
}

/// A label of a fixed width, so that what follows lines up.
pub fn row_label(ui: &mut Ui, text: impl Into<egui::WidgetText>, size: egui::Vec2) -> Response {
    ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_size(size);
        ui.add(egui::Label::new(text).truncate())
    })
    .inner
}

pub fn hint(ui: &mut Ui, text: impl Into<String>) -> Response {
    ui.add(egui::Label::new(RichText::new(text).small().color(WEAK)).wrap())
}

pub fn caption(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(bold(12.0)).color(WEAK));
}

pub fn primary(text: &str) -> Button<'static> {
    Button::new(RichText::new(text).font(bold(14.0)).color(Color32::WHITE)).fill(ACCENT_DARK)
}

pub fn danger(text: &str) -> Button<'static> {
    Button::new(RichText::new(text).font(bold(14.0)).color(Color32::WHITE)).fill(Color32::from_rgb(0x9C, 0x36, 0x36))
}

/// An on/off switch with a label.
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let galley = ui.painter().layout_no_wrap(label.to_owned(), TextStyle::Body.resolve(ui.style()), TEXT);
    let track = vec2(34.0, 18.0);
    let size = vec2(track.x + 8.0 + galley.size().x, ui.spacing().interact_size.y);
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::selected(Role::Switch, ui.is_enabled(), *on, label));
    let t = ui.ctx().animate_bool(response.id, *on);
    let track = egui::Rect::from_min_size(egui::pos2(rect.left(), rect.center().y - track.y / 2.0), track);
    let edge = if response.hovered() || response.has_focus() { ACCENT } else { LINE };
    ui.painter().rect(track, 9.0, mix(BACKGROUND, ACCENT_DARK, t), Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    let x = egui::lerp(track.left() + 9.0..=track.right() - 9.0, t);
    ui.painter().circle_filled(egui::pos2(x, track.center().y), 6.0, mix(WEAK, Color32::WHITE, t));
    ui.painter().galley(egui::pos2(track.right() + 8.0, rect.center().y - galley.size().y / 2.0), galley, TEXT);
    response
}

/// A row in one of the lists at the left. Returns the row and its menu button.
pub fn list_row(ui: &mut Ui, selected: bool, badge: Option<String>, text: &str, paint_right: impl FnOnce(&egui::Painter, egui::Pos2)) -> (Response, Response) {
    let size = Vec2::new(ui.available_width(), 32.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, text));
    let menu_rect = egui::Rect::from_min_max(egui::pos2(rect.right() - 28.0, rect.top()), rect.max).shrink(4.0);
    let menu = ui.interact(menu_rect, response.id.with("menu"), Sense::click());
    menu.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Options for {text}")));

    let painter = ui.painter();
    let fill = match (selected, response.hovered() || menu.hovered()) {
        (true, _) => ACCENT_DARK,
        (_, true) => RAISED,
        _ => Color32::TRANSPARENT,
    };
    painter.rect_filled(rect, 7.0, fill);
    if response.has_focus() {
        painter.rect_stroke(rect, 7.0, Stroke::new(1.0, ACCENT), egui::StrokeKind::Inside);
    }
    let mut x = rect.left() + 10.0;
    if let Some(badge) = badge {
        let color = if selected { Color32::WHITE } else { WEAK };
        painter.text(egui::pos2(x + 8.0, rect.center().y), Align2::CENTER_CENTER, badge, bold(12.0), color);
        x += 24.0;
    }
    let clip = egui::Rect::from_min_max(egui::pos2(x, rect.top()), egui::pos2(rect.right() - 58.0, rect.bottom()));
    painter.with_clip_rect(clip.intersect(painter.clip_rect())).text(egui::pos2(x, rect.center().y), Align2::LEFT_CENTER, text, regular(14.0), if selected { Color32::WHITE } else { TEXT });
    paint_right(painter, egui::pos2(rect.right() - 34.0, rect.center().y));
    if menu.hovered() || menu.has_focus() {
        painter.rect_filled(menu_rect, 5.0, Color32::from_white_alpha(30));
    }
    for i in -1..=1 {
        painter.circle_filled(menu_rect.center() + vec2(i as f32 * 5.0, 0.0), 1.5, if selected { Color32::WHITE } else { WEAK });
    }
    (response, menu)
}
