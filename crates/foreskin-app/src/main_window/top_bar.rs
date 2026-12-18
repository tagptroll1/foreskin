//! The top bar (`MainForm.Designer.cs`).

use eframe::egui::{self, Color32, vec2};
use foreskin_graph::graph::RateUnit;

use super::Action;
use crate::settings::store::Settings;

/// Same format as the release tag CI creates from the Cargo version: `v0.7`, or `v0.7.1` when the patch isn't 0.
fn format_version(major: &str, minor: &str, patch: &str) -> String {
    if patch == "0" {
        format!("v{major}.{minor}")
    } else {
        format!("v{major}.{minor}.{patch}")
    }
}

fn version_label() -> String {
    format_version(
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH"),
    )
}

const BUTTON_SIZE: egui::Vec2 = vec2(110.0, 24.0);

/// A button of the grid.
#[derive(Debug, Clone, Copy)]
struct ButtonSpec {
    label: &'static str,
    action: Action,
}

const fn wired(label: &'static str, action: Action) -> ButtonSpec {
    ButtonSpec { label, action }
}

/// Rows of the button grid.
const BUTTONS: [&[ButtonSpec]; 4] = [
    &[
        wired("New Graph", Action::New),
        wired("Import Graph", Action::Import),
        wired("Settings", Action::Settings),
    ],
    &[
        wired("Save", Action::Save),
        wired("Add Item", Action::AddItem),
        wired("Export Image", Action::ExportImage),
    ],
    &[
        wired("Save As", Action::SaveAs),
        wired("Add Recipe", Action::AddRecipe),
        wired("Help / Git repo", Action::Help),
    ],
    &[
        wired("Load", Action::Load),
        wired("Autoconnect", Action::Autoconnect),
        wired("Check for Updates", Action::CheckUpdates),
    ],
];

/// The entries of a gridline dropdown; "none" is spelled differently in the two.
fn gridline_label(index: i32, none: &str) -> String {
    match index {
        1.. => (1 << (index - 1)).to_string(),
        _ => none.to_string(),
    }
}

fn buttons(ui: &mut egui::Ui, action: &mut Option<Action>) {
    egui::Grid::new("buttons").show(ui, |ui| {
        for row in BUTTONS {
            for spec in row {
                if ui.add(egui::Button::new(spec.label).min_size(BUTTON_SIZE)).clicked() {
                    *action = Some(spec.action);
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
            let align = egui::Button::new("Align Selected").min_size(vec2(180.0, 22.0));
            if ui.add(align).clicked() {
                *action = Some(Action::AlignSelected);
            }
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
            let summary = egui::Button::new("Show Graph Summary").min_size(vec2(180.0, 22.0));
            if ui.add(summary).clicked() {
                *action = Some(Action::Summary);
            }
            let mut icons = settings.icons_only_view;
            if ui.checkbox(&mut icons, "Icon View").changed() {
                *action = Some(Action::IconView(icons));
            }
            let mut pause = paused;
            let label = egui::RichText::new("Pause all calculations").strong();
            if ui.checkbox(&mut pause, label).changed() {
                *action = Some(Action::Paused(pause));
            }
        });
    });
}

/// The button switching between graph and map names the other one.
fn map_toggle_label(map_shown: bool) -> &'static str {
    if map_shown { "Graph" } else { "Map" }
}

/// A small up arrow, painted like the number step arrows: a font may not have the glyph.
/// Clicking it shows the update window; `tooltip` says what is available.
fn update_arrow(ui: &mut egui::Ui, tooltip: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(14.0, 16.0), egui::Sense::click());
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tooltip);
    let color = if response.hovered() {
        Color32::from_rgb(140, 255, 140)
    } else {
        Color32::from_rgb(60, 200, 60)
    };
    let painter = ui.painter();
    let (center, top) = (rect.center_top().x, rect.top() + 1.0);
    let head = vec![
        egui::pos2(center, top),
        egui::pos2(rect.right() - 1.0, top + 7.0),
        egui::pos2(rect.left() + 1.0, top + 7.0),
    ];
    painter.add(egui::Shape::convex_polygon(head, color, egui::Stroke::NONE));
    let stem = egui::Rect::from_min_max(
        egui::pos2(center - 2.0, top + 7.0),
        egui::pos2(center + 2.0, rect.bottom() - 1.0),
    );
    painter.rect_filled(stem, 0.0, color);
    response.clicked()
}

pub(super) fn show(
    ui: &mut egui::Ui,
    settings: &Settings,
    paused: bool,
    map_shown: bool,
    update: Option<&str>,
) -> Option<Action> {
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
                    // Not Foreman's, so not part of its button grid.
                    let toggle = egui::Button::new(map_toggle_label(map_shown)).min_size(BUTTON_SIZE);
                    if ui.add(toggle).clicked() {
                        action = Some(Action::ToggleMap);
                    }
                    ui.label(version_label());
                    // Right to left: this lands just left of the label.
                    if let Some(tooltip) = update
                        && update_arrow(ui, tooltip)
                    {
                        action = Some(Action::ShowUpdate);
                    }
                });
            });
        });
    action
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
                vec!["Load", "Autoconnect", "Check for Updates"],
            ]
        );
        let export = BUTTONS[1][2];
        assert_eq!((export.label, export.action), ("Export Image", Action::ExportImage));
        assert_eq!(BUTTONS[3][2].action, Action::CheckUpdates);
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

    fn count_paths(shape: &egui::Shape) -> usize {
        match shape {
            egui::Shape::Path(_) => 1,
            egui::Shape::Vec(shapes) => shapes.iter().map(count_paths).sum(),
            _ => 0,
        }
    }

    /// The painted paths of one frame of the bar.
    fn drawn_paths(ctx: &egui::Context, update: Option<&str>) -> usize {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 800.0))),
            ..Default::default()
        };
        let settings = Settings::default();
        let mut output = ctx.run_ui(input, |ui| {
            show(ui, &settings, false, false, update);
        });
        output.textures_delta.clear();
        output.shapes.iter().map(|clipped| count_paths(&clipped.shape)).sum()
    }

    /// The arrow is a painted shape that only exists while an update is known.
    #[test]
    fn the_update_arrow_is_painted_only_with_an_update() {
        let ctx = egui::Context::default();
        drawn_paths(&ctx, None);
        let without = drawn_paths(&ctx, None);
        let with = drawn_paths(&ctx, Some("Foreskin v0.8 is available (you have v0.7)"));
        assert_eq!(with, without + 1);
    }

    /// The texts of one frame of the bar, drawn without a window.
    fn drawn_texts(ctx: &egui::Context, settings: &Settings, map_shown: bool) -> Vec<String> {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(1280.0, 800.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            show(ui, settings, false, map_shown, None);
        });
        // There is no painter to hand the font textures to.
        output.textures_delta.clear();
        let mut texts = Vec::new();
        for clipped in output.shapes {
            collect_texts(&clipped.shape, &mut texts);
        }
        texts
    }

    #[test]
    fn the_map_toggle_names_the_other_view() {
        let settings = Settings::default();
        for (map_shown, label, other) in [(false, "Map", "Graph"), (true, "Graph", "Map")] {
            let ctx = egui::Context::default();
            drawn_texts(&ctx, &settings, map_shown);
            let texts = drawn_texts(&ctx, &settings, map_shown);
            assert!(texts.iter().any(|t| t == label), "{label} is not drawn: {texts:?}");
            assert!(!texts.iter().any(|t| t == other), "{other} is drawn: {texts:?}");
        }
        assert!(BUTTONS.iter().copied().flatten().all(|b| b.action != Action::ToggleMap));
    }

    #[test]
    fn version_format_drops_zero_patch() {
        assert_eq!(format_version("0", "7", "0"), "v0.7");
        assert_eq!(format_version("0", "7", "1"), "v0.7.1");
        assert_eq!(format_version("1", "0", "0"), "v1.0");
    }

    /// The whole bar draws without a window and shows every label.
    #[test]
    fn every_control_is_drawn() {
        let ctx = egui::Context::default();
        let settings = Settings::default();
        // The first frame of a grid only measures it.
        drawn_texts(&ctx, &settings, false);
        let texts = drawn_texts(&ctx, &settings, false);
        let version = version_label();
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
            version.as_str(),
        ];
        let grid = BUTTONS.iter().flat_map(|row| row.iter().map(|b| b.label));
        for label in grid.chain(others) {
            assert!(texts.iter().any(|t| t == label), "{label} is not drawn: {texts:?}");
        }
    }
}
