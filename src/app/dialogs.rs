//! Small dialogs: new layout, new name, and confirmation before deleting.

use super::board;
use super::theme::{self, ACCENT, BAD, LINE, WEAK};
use crate::keyboard::KEYBOARDS;
use crate::layout::Layout;
use crate::storage::Library;
use eframe::egui::{self, Context, Frame, RichText, Stroke, TextEdit, Ui};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Template {
    Standard,
    Dumheter,
    Copy,
}

pub enum Dialog {
    New { name: String, keyboard: &'static str, template: Template },
    RenameLayout { name: String },
    RenameLayer { layer: usize, name: String },
    DeleteLayout,
}

/// What the user decided.
pub enum Answer {
    Create(Box<Layout>),
    RenameLayout(String),
    RenameLayer(usize, String),
    DeleteLayout,
}

impl Dialog {
    /// Shows the dialog. Returns whether it stays open, and the answer.
    pub fn show(&mut self, ctx: &Context, library: &Library, current: Option<usize>) -> (bool, Option<Answer>) {
        let mut answer = None;
        let layout = current.map(|i| &library.entries[i].layout);
        let modal = theme::modal(ctx, "dialog").show(ctx, |ui| match self {
            Self::New { name, keyboard, template } => {
                ui.set_width(460.0);
                ui.heading("New layout");
                ui.add_space(6.0);
                theme::caption(ui, "KEYBOARD");
                for k in KEYBOARDS {
                    let chosen = k.id == *keyboard;
                    let frame = Frame::new().fill(theme::PANEL).stroke(Stroke::new(if chosen { 2.0 } else { 1.0 }, if chosen { ACCENT } else { LINE })).corner_radius(8).inner_margin(12);
                    let response = frame
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                board::mini(ui, 190.0, &[], 0.0);
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(k.name).font(theme::bold(18.0)));
                                    theme::hint(ui, k.summary);
                                });
                            });
                        })
                        .response
                        .interact(egui::Sense::click());
                    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, chosen, k.name));
                    if response.clicked() {
                        *keyboard = k.id;
                    }
                }
                ui.add_space(4.0);
                theme::caption(ui, "NAME");
                let entered = name_field(ui, name, "For example: Work");
                ui.add_space(4.0);
                theme::caption(ui, "START WITH");
                ui.radio_value(template, Template::Standard, "Standard QWERTY, with an Fn layer");
                ui.radio_value(template, Template::Dumheter, "dumheter's layout: Colemak, Fn and QWERTY layers");
                if let Some(layout) = layout {
                    ui.radio_value(template, Template::Copy, format!("A copy of \"{}\"", layout.name));
                }
                let problem = library.check_name(name, None);
                if buttons(ui, theme::primary("Create"), &problem, name.is_empty()) || entered && problem.is_ok() {
                    let mut new = match (*template, layout) {
                        (Template::Dumheter, _) => Layout::dumheter(name),
                        (Template::Copy, Some(layout)) => Layout { name: name.clone(), ..layout.clone() },
                        _ => Layout { language: layout.map(|l| l.language).unwrap_or_default(), ..Layout::new(name, keyboard) },
                    };
                    new.keyboard = (*keyboard).to_owned();
                    answer = Some(Answer::Create(Box::new(new)));
                }
            }
            Self::RenameLayout { name } => {
                ui.set_width(340.0);
                ui.heading("Rename layout");
                theme::hint(ui, "Its file gets the same name.");
                let entered = name_field(ui, name, "");
                let problem = library.check_name(name, current);
                if buttons(ui, theme::primary("Rename"), &problem, false) || entered && problem.is_ok() {
                    answer = Some(Answer::RenameLayout(name.clone()));
                }
            }
            Self::RenameLayer { layer, name } => {
                ui.set_width(340.0);
                ui.heading("Rename layer");
                let entered = name_field(ui, name, "");
                let problem = if name.trim().is_empty() { Err("Enter a name".to_owned()) } else { Ok(()) };
                if buttons(ui, theme::primary("Rename"), &problem, false) || entered && problem.is_ok() {
                    answer = Some(Answer::RenameLayer(*layer, name.trim().to_owned()));
                }
            }
            Self::DeleteLayout => {
                ui.set_width(380.0);
                ui.heading("Delete layout");
                if let Some(i) = current {
                    ui.label(format!("Delete \"{}\" and its file? This cannot be undone.", library.entries[i].layout.name));
                    ui.label(RichText::new(library.entries[i].path.display().to_string()).small().color(WEAK));
                }
                if buttons(ui, theme::danger("Delete"), &Ok(()), false) {
                    answer = Some(Answer::DeleteLayout);
                }
            }
        });
        (answer.is_none() && !modal.should_close(), answer)
    }
}

/// Returns whether Enter was pressed in it.
fn name_field(ui: &mut Ui, name: &mut String, hint: &str) -> bool {
    let field = ui.add(TextEdit::singleline(name).hint_text(hint).desired_width(f32::INFINITY).char_limit(60));
    field.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Name"));
    let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    // Ready to type right away, unless something else was clicked.
    if ui.memory(|m| m.focused().is_none()) && !entered {
        field.request_focus();
    }
    entered
}

/// The buttons at the bottom. Returns whether the main one was clicked.
fn buttons(ui: &mut Ui, main: egui::Button<'_>, problem: &Result<(), String>, quiet: bool) -> bool {
    ui.add_space(6.0);
    let mut clicked = false;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        clicked = ui.add_enabled(problem.is_ok(), main).clicked();
        if ui.button("Cancel").clicked() {
            ui.close();
        }
        if let Err(problem) = problem
            && !quiet
        {
            ui.colored_label(BAD, problem);
        }
    });
    clicked
}
