//! The Lights tab: underglow, colours per layer and lock, and the single lights.

use super::effects::{self, Locks};
use super::theme::{self, ACCENT, LINE, WEAK};
use crate::keyboard::{INDICATOR_NAMES, RGB_LEDS};
use crate::layout::{Colors, Effect, Layout, Rgb};
use eframe::egui::{self, Color32, ComboBox, RichText, Sense, Slider, Stroke, StrokeKind, Ui, WidgetInfo, Role, vec2};

/// When the colours that are being edited apply.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Target {
    #[default]
    Layer,
    Num,
    Caps,
    Scroll,
}

#[derive(Default)]
pub struct State {
    target: Target,
    pub leds: [bool; RGB_LEDS],
}

const PALETTE: [Rgb; 12] = [
    [255, 0, 0], [255, 90, 0], [255, 190, 0], [120, 255, 0], [0, 255, 60], [0, 255, 200],
    [0, 150, 255], [0, 40, 255], [120, 0, 255], [255, 0, 200], [255, 255, 255], [0, 0, 0],
];

pub fn show(ui: &mut Ui, state: &mut State, layout: &mut Layout, layer: usize, locks: &mut Locks) {
    ui.columns(3, |ui| {
        underglow(&mut ui[0], layout);
        colors(&mut ui[1], state, layout, layer, locks);
        single_lights(&mut ui[2], layout, locks);
    });
}

fn underglow(ui: &mut Ui, layout: &mut Layout) {
    let glow = &mut layout.underglow;
    theme::card(ui, "Underglow", |ui| {
        theme::switch(ui, &mut glow.enabled, "On");
        // What is left beside the names, and for the sliders also beside their value.
        let field = (ui.available_width() - 84.0).clamp(90.0, 170.0);
        ui.spacing_mut().slider_width = (ui.available_width() - 152.0).clamp(50.0, 150.0);
        egui::Grid::new("underglow").num_columns(2).spacing([10.0, 8.0]).show(ui, |ui| {
            ui.label("Effect");
            ComboBox::from_id_salt("effect").selected_text(glow.effect.name()).width(field).show_ui(ui, |ui| {
                for effect in Effect::ALL {
                    if ui.selectable_label(glow.effect == effect, effect.name()).clicked() && glow.effect != effect {
                        glow.effect = effect;
                        glow.variant = 1;
                    }
                }
            });
            ui.end_row();
            if glow.effect.variants() > 1 {
                ui.label("Variant");
                ComboBox::from_id_salt("variant").selected_text(glow.effect.variant_name(glow.variant)).width(field).show_ui(ui, |ui| {
                    for v in 1..=glow.effect.variants() {
                        ui.selectable_value(&mut glow.variant, v, glow.effect.variant_name(v));
                    }
                });
                ui.end_row();
            }
            if glow.effect.uses_hue() {
                ui.label("Colour");
                hue_bar(ui, &mut glow.hue, glow.saturation);
                ui.end_row();
            }
            if glow.effect != Effect::RgbTest {
                let label = ui.label("Saturation").id;
                percent(ui, &mut glow.saturation).labelled_by(label);
                ui.end_row();
            }
            if !matches!(glow.effect, Effect::RgbTest | Effect::Breathing) {
                let label = ui.label("Brightness").id;
                percent(ui, &mut glow.brightness).labelled_by(label);
                ui.end_row();
            }
        });
        theme::hint(ui, "What the RGB LEDs show when no layer or lock below changes them.");
    });
}

fn percent(ui: &mut Ui, value: &mut u8) -> egui::Response {
    ui.add(Slider::new(value, 0..=255).custom_formatter(|v, _| format!("{:.0} %", v / 2.55)).custom_parser(|t| t.trim().trim_end_matches('%').trim().parse::<f64>().ok().map(|v| (v * 2.55).round())))
}

/// A rainbow to pick the hue from.
fn hue_bar(ui: &mut Ui, hue: &mut u16, saturation: u8) {
    ui.horizontal(|ui| {
        let (rect, mut response) = ui.allocate_exact_size(vec2(ui.spacing().slider_width, 18.0), Sense::click_and_drag());
        if let Some(at) = response.interact_pointer_pos() {
            *hue = (egui::remap_clamp(at.x, rect.x_range(), 0.0..=359.0)).round() as u16;
            response.mark_changed();
        }
        response.widget_info(|| WidgetInfo::slider(ui.is_enabled(), *hue as f64, "Hue"));
        let mut mesh = egui::Mesh::default();
        const STEPS: u32 = 36;
        for i in 0..=STEPS {
            let t = i as f32 / STEPS as f32;
            let [r, g, b] = effects::hsv((t * 360.0) as u16, saturation, 255);
            let x = egui::lerp(rect.x_range(), t);
            mesh.colored_vertex(egui::pos2(x, rect.top()), Color32::from_rgb(r, g, b));
            mesh.colored_vertex(egui::pos2(x, rect.bottom()), Color32::from_rgb(r, g, b));
            if i > 0 {
                let n = i * 2;
                mesh.add_triangle(n - 2, n - 1, n);
                mesh.add_triangle(n - 1, n, n + 1);
            }
        }
        ui.painter().add(egui::Shape::mesh(mesh));
        ui.painter().rect_stroke(rect, 3.0, Stroke::new(1.0, LINE), StrokeKind::Outside);
        let [r, g, b] = effects::hsv(*hue, saturation, 255);
        let x = egui::remap(*hue as f32, 0.0..=359.0, rect.x_range());
        ui.painter().circle(egui::pos2(x, rect.center().y), 9.0, Color32::from_rgb(r, g, b), Stroke::new(2.0, Color32::WHITE));
        ui.add(egui::DragValue::new(hue).range(0..=359).suffix("°"));
    });
}

fn target_colors(layout: &mut Layout, target: Target, layer: usize) -> &mut Colors {
    match target {
        Target::Layer => &mut layout.layers[layer].colors,
        Target::Num => &mut layout.lock_colors.num,
        Target::Caps => &mut layout.lock_colors.caps,
        Target::Scroll => &mut layout.lock_colors.scroll,
    }
}

fn colors(ui: &mut Ui, state: &mut State, layout: &mut Layout, layer: usize, locks: &mut Locks) {
    theme::card(ui, "Colours for a layer or lock", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for (target, name) in [
                (Target::Layer, format!("Layer {}", layout.layers[layer].name)),
                (Target::Num, "Num Lock".to_owned()),
                (Target::Caps, "Caps Lock".to_owned()),
                (Target::Scroll, "Scroll Lock".to_owned()),
            ] {
                if ui.selectable_label(state.target == target, name).clicked() {
                    state.target = target;
                    // Show the result on the keyboard above.
                    *locks = Locks { num: target == Target::Num, caps: target == Target::Caps, scroll: target == Target::Scroll };
                }
            }
        });
        let colors = target_colors(layout, state.target, layer);
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            for (i, color) in colors.iter().enumerate() {
                if led_button(ui, i, *color, state.leds[i]).clicked() {
                    state.leds[i] = !state.leds[i];
                }
            }
        });
        let everything = state.leds.iter().all(|s| !s);
        let chosen = |i: usize| everything || state.leds[i];
        let mut set = |new: Option<Rgb>| (0..RGB_LEDS).filter(|i| chosen(*i)).for_each(|i| colors[i] = new);
        ui.label(RichText::new(if everything { "Set all LEDs to" } else { "Set the selected LEDs to" }).color(WEAK));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
            for [r, g, b] in PALETTE {
                let (rect, response) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
                let name = if [r, g, b] == [0, 0, 0] { "Off".to_owned() } else { format!("Colour #{r:02X}{g:02X}{b:02X}") };
                response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
                let edge = if response.hovered() { Color32::WHITE } else { LINE };
                ui.painter().rect(rect, 5.0, Color32::from_rgb(r, g, b), Stroke::new(1.5, edge), StrokeKind::Inside);
                if response.on_hover_text(name).clicked() {
                    set(Some([r, g, b]));
                }
            }
        });
        let first = (0..RGB_LEDS).find(|i| chosen(*i)).and_then(|i| target_colors(layout, state.target, layer)[i]);
        let colors = target_colors(layout, state.target, layer);
        ui.horizontal(|ui| {
            let mut color = first.unwrap_or([0, 150, 255]);
            if ui.color_edit_button_srgb(&mut color).on_hover_text("Any other colour").changed() {
                (0..RGB_LEDS).filter(|i| chosen(*i)).for_each(|i| colors[i] = Some(color));
            }
            let any = (0..RGB_LEDS).any(|i| chosen(i) && colors[i].is_some());
            if ui.add_enabled(any, egui::Button::new("No change")).on_hover_text("Leave these LEDs as the underglow, or a lower layer, has them").clicked() {
                (0..RGB_LEDS).filter(|i| chosen(*i)).for_each(|i| colors[i] = None);
            }
        });
        theme::hint(ui, "Click LEDs here or around the keyboard to select them. Higher layers win over lower ones, and locks win over layers. Where the LEDs sit on screen is a guess, but their numbers are right.");
    });
}

fn led_button(ui: &mut Ui, i: usize, color: Option<Rgb>, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, format!("Select LED {}", i + 1)));
    let edge = if selected { Stroke::new(3.0, ACCENT) } else { Stroke::new(1.5, if response.hovered() { WEAK } else { LINE }) };
    let painter = ui.painter();
    let [r, g, b] = color.unwrap_or([0x19, 0x1D, 0x24]);
    painter.circle(rect.center(), 15.0, Color32::from_rgb(r, g, b), edge);
    if color.is_none() {
        painter.line_segment([rect.center() + vec2(-8.0, 8.0), rect.center() + vec2(8.0, -8.0)], Stroke::new(1.5, LINE));
    }
    let ink = if color.is_some() && r as u32 * 3 + g as u32 * 6 + b as u32 > 1300 { Color32::BLACK } else { Color32::WHITE };
    painter.text(rect.center(), egui::Align2::CENTER_CENTER, i + 1, theme::bold(13.0), ink);
    response.on_hover_text(match color {
        Some([0, 0, 0]) => format!("LED {}: off", i + 1),
        Some([r, g, b]) => format!("LED {}: #{r:02X}{g:02X}{b:02X}", i + 1),
        None => format!("LED {}: no change", i + 1),
    })
}

fn single_lights(ui: &mut Ui, layout: &mut Layout, locks: &mut Locks) {
    theme::card(ui, "Single-colour lights", |ui| {
        let names: Vec<String> = layout.layers.iter().map(|l| l.name.clone()).collect();
        for (i, light) in layout.indicators.all_mut().into_iter().enumerate() {
            let (name, about) = INDICATOR_NAMES[i];
            ui.push_id(i, |ui| {
                ui.horizontal(|ui| {
                    theme::row_label(ui, name, vec2(92.0, 26.0)).on_hover_text(about);
                    let layers = names.iter().enumerate().filter(|(l, _)| light.layers >> l & 1 != 0).map(|(_, n)| n.as_str());
                    let flags = [(light.always, "always"), (light.num_lock, "Num Lock"), (light.caps_lock, "Caps Lock"), (light.scroll_lock, "Scroll Lock")];
                    let reasons: Vec<&str> = flags.into_iter().filter(|(on, _)| *on).map(|(_, t)| t).chain(layers).collect();
                    let text = match (reasons.is_empty(), light.invert) {
                        (true, false) => "never on".to_owned(),
                        (true, true) => "always on".to_owned(),
                        (false, false) => format!("on: {}", reasons.join(", ")),
                        (false, true) => format!("off: {}", reasons.join(", ")),
                    };
                    let button = ui.add_sized([ui.available_width(), 26.0], egui::Button::new(text).truncate());
                    egui::Popup::menu(&button).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                        ui.set_min_width(200.0);
                        theme::caption(ui, "ON WHEN ANY OF THESE");
                        ui.checkbox(&mut light.always, "Always");
                        ui.checkbox(&mut light.num_lock, "Num Lock is on");
                        ui.checkbox(&mut light.caps_lock, "Caps Lock is on");
                        ui.checkbox(&mut light.scroll_lock, "Scroll Lock is on");
                        for (l, name) in names.iter().enumerate() {
                            let mut on = light.layers >> l & 1 != 0;
                            if ui.checkbox(&mut on, format!("Layer {name} is active")).changed() {
                                light.layers ^= 1 << l;
                            }
                        }
                        ui.separator();
                        ui.checkbox(&mut light.invert, "The other way around").on_hover_text("Off in these cases, and on otherwise");
                    });
                });
            });
        }
        theme::hint(ui, "Three lights on the circuit board, and the lights inside the key switches.");
        ui.separator();
        theme::caption(ui, "SHOW THE KEYBOARD ABOVE WITH");
        ui.horizontal_wrapped(|ui| {
            theme::switch(ui, &mut locks.num, "Num");
            theme::switch(ui, &mut locks.caps, "Caps");
            theme::switch(ui, &mut locks.scroll, "Scroll");
        });
    });
}
