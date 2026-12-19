//! Shows the open context menu.

use eframe::egui;
use foreskin_graph::session::PasteSelection;

use super::menu::{Action, Entry, Menu};

pub enum Response {
    Open,
    /// Clicked outside or Escape.
    Closed,
    Chosen(Action),
}

fn show_entry(ui: &mut egui::Ui, entry: &Entry, paste: &mut PasteSelection, chosen: &mut Option<Action>) {
    match entry {
        Entry::Item { label, enabled, action } => {
            let button = egui::Button::new(*label).frame_when_inactive(false);
            if ui.add_enabled(*enabled, button).clicked() {
                *chosen = Some(action.clone());
            }
        }
        Entry::Check { label, option } => {
            ui.checkbox(option.checked(paste), *label);
        }
        Entry::Choice {
            label,
            selected,
            action,
        } => {
            if ui.selectable_label(*selected, *label).clicked() {
                *chosen = Some(action.clone());
            }
        }
        Entry::Submenu { label, entries } => {
            ui.menu_button(*label, |ui| {
                for entry in entries {
                    show_entry(ui, entry, paste, chosen);
                }
            });
        }
        Entry::Separator => {
            ui.separator();
        }
    }
}

pub fn show(ctx: &egui::Context, menu: &Menu, paste: &mut PasteSelection) -> Response {
    let mut chosen = None;
    let area = egui::Area::new(egui::Id::unique("canvas-menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(menu.screen)
        .constrain(true)
        .show(ctx, |ui| {
            egui::Frame::menu(ui.style()).show(ui, |ui| {
                ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
                    ui.set_max_width(260.0);
                    for entry in &menu.entries {
                        show_entry(ui, entry, paste, &mut chosen);
                    }
                });
            });
        });
    if let Some(action) = chosen {
        return Response::Chosen(action);
    }
    let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    if escape || area.response.clicked_elsewhere() {
        Response::Closed
    } else {
        Response::Open
    }
}
