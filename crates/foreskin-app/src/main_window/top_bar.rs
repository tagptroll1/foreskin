//! The top bar (`MainForm.Designer.cs`) and the graph area placeholder.

use eframe::egui::{self, Color32, vec2};
use foreskin_graph::graph::RateUnit;

use super::Action;
use crate::document::Document;
use crate::settings::store::Settings;

const NOT_PORTED: &str = "Not ported yet";
const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));
const BUTTON_SIZE: egui::Vec2 = vec2(110.0, 24.0);
const CANVAS: Color32 = Color32::from_rgb(23, 23, 23);

/// A button of the grid; without an action it is not ported yet.
#[derive(Debug, Clone, Copy)]
struct ButtonSpec {
    label: &'static str,
    action: Option<Action>,
}

const fn wired(label: &'static str, action: Action) -> ButtonSpec {
    ButtonSpec {
        label,
        action: Some(action),
    }
}

const fn unported(label: &'static str) -> ButtonSpec {
    ButtonSpec { label, action: None }
}

/// Rows of the button grid.
const BUTTONS: [&[ButtonSpec]; 4] = [
    &[
        wired("New Graph", Action::New),
        wired("Import Graph", Action::Import),
        unported("Settings"),
    ],
    &[
        wired("Save", Action::Save),
        unported("Add Item"),
        unported("Export Image"),
    ],
    &[
        wired("Save As", Action::SaveAs),
        unported("Add Recipe"),
        wired("Help / Git repo", Action::Help),
    ],
    &[wired("Load", Action::Load), unported("Autoconnect")],
];

/// The entries of a gridline dropdown; "none" is spelled differently in the two.
fn gridline_label(index: i32, none: &str) -> String {
    match index {
        1.. => (1 << (index - 1)).to_string(),
        _ => none.to_string(),
    }
}

fn disabled_button(ui: &mut egui::Ui, label: &str, size: egui::Vec2) {
    ui.add_enabled(false, egui::Button::new(label).min_size(size))
        .on_disabled_hover_text(NOT_PORTED);
}

fn buttons(ui: &mut egui::Ui, action: &mut Option<Action>) {
    egui::Grid::new("buttons").show(ui, |ui| {
        for row in BUTTONS {
            for spec in row {
                match spec.action {
                    Some(wanted) => {
                        if ui.add(egui::Button::new(spec.label).min_size(BUTTON_SIZE)).clicked() {
                            *action = Some(wanted);
                        }
                    }
                    None => disabled_button(ui, spec.label, BUTTON_SIZE),
                }
            }
            ui.end_row();
        }
    });
}

fn gridline_dropdown(ui: &mut egui::Ui, id: &str, selected: i32, none: &str) -> Option<i32> {
    let mut chosen = None;
    egui::ComboBox::from_id_salt(id)
        .width(70.0)
        .selected_text(gridline_label(selected, none))
        .show_ui(ui, |ui| {
            for index in 0..=crate::settings::store::GRIDLINE_STEPS {
                let label = gridline_label(index, none);
                if ui.selectable_label(index == selected, label).clicked() {
                    chosen = Some(index);
                }
            }
        });
    chosen
}

fn gridlines(ui: &mut egui::Ui, settings: &Settings, action: &mut Option<Action>) {
    ui.group(|ui| {
        ui.vertical(|ui| {
            ui.label("Gridlines (2n scaling)");
            egui::Grid::new("gridlines").show(ui, |ui| {
                ui.label("Minor Gridlines:");
                if let Some(index) = gridline_dropdown(ui, "minor", settings.minor_gridlines, "none") {
                    *action = Some(Action::MinorGridlines(index));
                }
                ui.end_row();
                ui.label("Major Gridlines:");
                if let Some(index) = gridline_dropdown(ui, "major", settings.major_gridlines, "None") {
                    *action = Some(Action::MajorGridlines(index));
                }
                ui.end_row();
            });
            let mut show = settings.alt_gridlines;
            if ui.checkbox(&mut show, "Show Gridlines").changed() {
                *action = Some(Action::ShowGridlines(show));
            }
            disabled_button(ui, "Align Selected", vec2(180.0, 22.0));
        });
    });
}

fn graph_options(ui: &mut egui::Ui, settings: &Settings, paused: bool, action: &mut Option<Action>) {
    ui.group(|ui| {
        ui.vertical(|ui| {
            ui.label("Graph Options:");
            ui.horizontal(|ui| {
                ui.label("Base Time:");
                let selected = settings.rate_unit();
                egui::ComboBox::from_id_salt("rate")
                    .width(110.0)
                    .selected_text(selected.name())
                    .show_ui(ui, |ui| {
                        for unit in RateUnit::ALL {
                            if ui.selectable_label(unit == selected, unit.name()).clicked() {
                                *action = Some(Action::Rate(unit));
                            }
                        }
                    });
            });
            disabled_button(ui, "Show Graph Summary", vec2(180.0, 22.0));
            let mut icons = settings.icons_only_view;
            ui.add_enabled(false, egui::Checkbox::new(&mut icons, "Icon View"))
                .on_disabled_hover_text(NOT_PORTED);
            let mut pause = paused;
            let label = egui::RichText::new("Pause all calculations").strong();
            if ui.checkbox(&mut pause, label).changed() {
                *action = Some(Action::Paused(pause));
            }
        });
    });
}

pub(super) fn show(ui: &mut egui::Ui, settings: &Settings, paused: bool) -> Option<Action> {
    let mut action = None;
    let frame = egui::Frame::new().fill(Color32::BLACK).inner_margin(6.0);
    egui::Panel::top("top-bar")
        .resizable(false)
        .exact_size(150.0)
        .frame(frame)
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                buttons(ui, &mut action);
                gridlines(ui, settings, &mut action);
                graph_options(ui, settings, paused, &mut action);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::BOTTOM), |ui| {
                    ui.label(VERSION);
                });
            });
        });
    action
}

pub(super) fn placeholder(ui: &mut egui::Ui, document: Option<&Document>) {
    let frame = egui::Frame::new().fill(CANVAS);
    egui::CentralPanel::default().frame(frame).show(ui, |ui| {
        if let Some(document) = document {
            let graph = document.session().graph();
            ui.centered_and_justified(|ui| {
                ui.label(format!(
                    "The graph view is not ported yet ({} nodes, {} links).",
                    graph.nodes().count(),
                    graph.links().count()
                ));
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_grid_has_foremans_labels() {
        let labels: Vec<Vec<&str>> = BUTTONS
            .iter()
            .map(|row| row.iter().map(|b| b.label).collect())
            .collect();
        assert_eq!(
            labels,
            [
                vec!["New Graph", "Import Graph", "Settings"],
                vec!["Save", "Add Item", "Export Image"],
                vec!["Save As", "Add Recipe", "Help / Git repo"],
                vec!["Load", "Autoconnect"],
            ]
        );
        let unported: Vec<&str> = BUTTONS
            .iter()
            .flat_map(|row| row.iter())
            .filter(|b| b.action.is_none())
            .map(|b| b.label)
            .collect();
        assert_eq!(
            unported,
            ["Settings", "Add Item", "Export Image", "Add Recipe", "Autoconnect"]
        );
    }

    #[test]
    fn gridline_entries() {
        let labels: Vec<String> = (0..=11).map(|i| gridline_label(i, "none")).collect();
        assert_eq!(
            labels,
            [
                "none", "1", "2", "4", "8", "16", "32", "64", "128", "256", "512", "1024"
            ]
        );
    }

    fn collect_texts(shape: &egui::Shape, texts: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(text) => texts.push(text.galley.text().to_string()),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect_texts(s, texts)),
            _ => {}
        }
    }

    /// The whole bar draws without a window and shows every label.
    #[test]
    fn every_control_is_drawn() {
        let ctx = egui::Context::default();
        let settings = Settings::default();
        let frame = || {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 800.0))),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                show(ui, &settings, false);
            });
            // There is no painter to hand the font textures to.
            output.textures_delta.clear();
            output.shapes
        };
        // The first frame of a grid only measures it.
        frame();
        let mut texts = Vec::new();
        for clipped in frame() {
            collect_texts(&clipped.shape, &mut texts);
        }
        let others = [
            "Gridlines (2n scaling)",
            "Minor Gridlines:",
            "Major Gridlines:",
            "Show Gridlines",
            "Align Selected",
            "Graph Options:",
            "Base Time:",
            "1 sec",
            "Show Graph Summary",
            "Icon View",
            "Pause all calculations",
            VERSION,
        ];
        let grid = BUTTONS.iter().flat_map(|row| row.iter().map(|b| b.label));
        for label in grid.chain(others) {
            assert!(texts.iter().any(|t| t == label), "{label} is not drawn: {texts:?}");
        }
    }
}
