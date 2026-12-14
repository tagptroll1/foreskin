//! The "Templates" side panel: the library list, New / Save / Delete, the name and the repeat.

use eframe::egui;
use foreskin_template::{Axis, Entry, Repeat};

use super::overlay::Toggles;
use super::session::{MAX_PERIOD, Session};
use super::stats_panel::{self, Line};
use crate::editors::widgets;

/// What a button of the panel asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum PanelAction {
    Open(Entry),
    New,
    Save,
    Delete,
}

fn axis_name(axis: Axis) -> &'static str {
    match axis {
        Axis::Horizontal => "Horizontal",
        Axis::Vertical => "Vertical",
    }
}

/// A name with `*` after it while there are unsaved changes.
pub fn marked(name: &str, dirty: bool) -> String {
    if dirty { format!("{name}*") } else { name.to_string() }
}

fn list(ui: &mut egui::Ui, entries: &[Entry], session: &Session) -> Option<PanelAction> {
    let dirty = session.is_dirty();
    let mut action = None;
    egui::ScrollArea::vertical()
        .id_salt("template-list")
        .max_height(240.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            if session.stem().is_none() {
                let _ = ui.selectable_label(true, marked(&session.name, dirty));
            }
            for entry in entries {
                let open = session.stem() == Some(entry.stem.as_str());
                let name = if open { &session.name } else { &entry.template.name };
                let text = marked(name, open && dirty);
                if ui.selectable_label(open, text).clicked() && !open {
                    action = Some(PanelAction::Open(entry.clone()));
                }
            }
        });
    action
}

fn repeat_controls(ui: &mut egui::Ui, session: &mut Session) {
    let mut repeats = session.repeat.is_some();
    if ui.checkbox(&mut repeats, "Repeats").changed() {
        session.set_repeating(repeats);
    }
    let Some(Repeat { axis, period }) = session.repeat else {
        return;
    };
    ui.horizontal(|ui| {
        ui.label("Axis:");
        let mut chosen = axis;
        egui::ComboBox::from_id_salt("template-axis")
            .selected_text(axis_name(axis))
            .show_ui(ui, |ui| {
                for option in [Axis::Horizontal, Axis::Vertical] {
                    ui.selectable_value(&mut chosen, option, axis_name(option));
                }
            });
        if chosen != axis {
            session.set_axis(chosen);
        }
    });
    ui.horizontal(|ui| {
        ui.label("Period:");
        if let Some(value) = widgets::number(ui, f64::from(period), f64::from(MAX_PERIOD), 1.0, 0) {
            session.set_period(value.round() as u32);
        }
        ui.label("tiles");
    });
}

/// The overlay checkboxes and the numbers of the segment.
fn segment(ui: &mut egui::Ui, toggles: &mut Toggles, lines: &[Line]) {
    ui.separator();
    ui.heading("Segment");
    ui.checkbox(&mut toggles.beacon_range, "Beacon range");
    ui.checkbox(&mut toggles.power, "Power");
    stats_panel::show(ui, lines);
}

pub fn show(
    ui: &mut egui::Ui,
    entries: &[Entry],
    session: &mut Session,
    (toggles, lines): (&mut Toggles, &[Line]),
) -> Option<PanelAction> {
    ui.heading("Templates");
    let mut action = list(ui, entries, session);
    ui.separator();
    ui.horizontal(|ui| {
        if ui.button("New").clicked() {
            action = Some(PanelAction::New);
        }
        let save = marked("Save", session.is_dirty());
        if ui.button(save).clicked() {
            action = Some(PanelAction::Save);
        }
        let delete = ui.add_enabled(session.stem().is_some(), egui::Button::new("Delete"));
        if delete.clicked() {
            action = Some(PanelAction::Delete);
        }
    });
    ui.separator();
    ui.horizontal(|ui| {
        ui.label("Name:");
        ui.add(egui::TextEdit::singleline(&mut session.name).desired_width(f32::INFINITY));
    });
    repeat_controls(ui, session);
    segment(ui, toggles, lines);
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsaved_changes_get_a_star() {
        assert_eq!(marked("Save", true), "Save*");
        assert_eq!(marked("Cables", false), "Cables");
    }
}
