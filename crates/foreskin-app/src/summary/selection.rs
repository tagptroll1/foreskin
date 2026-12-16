//! The window of the right-click "Summarize node / selection": a shopping list of the machines,
//! modules and beacons of some nodes. The numbers come from
//! `foreskin_graph::summary::summarize_selection`; this draws them.

use eframe::egui::{self, RichText};
use foreskin_data::model::DataCache;
use foreskin_graph::graph::Graph;
use foreskin_graph::nodes::NodeId;
use foreskin_graph::session::building_quantity_to_text;
use foreskin_graph::summary::{Entry, EntryIcon, SelectionSummary, summarize_selection};

use super::table_view::Painting;
use crate::icons::IconTextures;

const SIZE: egui::Vec2 = egui::vec2(420.0, 520.0);
const NONE_SELECTED: &str = "No recipe nodes selected.";

pub struct SelectionWindow {
    summary: SelectionSummary,
}

impl SelectionWindow {
    /// Reads the graph as it is now; it does not follow later changes. `round` is the round
    /// assembler count setting.
    pub fn open(graph: &Graph, data: &DataCache, ids: &[NodeId], round: bool) -> Self {
        Self {
            summary: summarize_selection(graph, data, ids, round),
        }
    }

    /// Shows the window; true when it was closed.
    pub fn show(&mut self, ctx: &egui::Context, data: &DataCache, textures: &mut IconTextures) -> bool {
        let mut close = false;
        let mut painting = Painting { data, textures };
        let response = egui::Modal::new(egui::Id::unique("selection-summary")).show(ctx, |ui| {
            ui.set_min_size(SIZE);
            ui.set_max_size(SIZE);
            ui.strong("Selection summary:");
            ui.separator();
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .max_height(ui.available_height() - 40.0)
                .show(ui, |ui| self.sections(ui, &mut painting));
            ui.separator();
            close = ui.button("Close").clicked();
        });
        close || response.should_close()
    }

    fn sections(&self, ui: &mut egui::Ui, painting: &mut Painting) {
        let summary = &self.summary;
        if summary.is_empty() {
            ui.label(NONE_SELECTED);
            return;
        }
        let round = summary.round;
        section(ui, painting, "Machines", &summary.machines, round);
        section(ui, painting, "Modules", &summary.modules, round);
        section(ui, painting, "Beacons (N per machine)", &summary.beacons, round);
        section(ui, painting, "Beacon modules", &summary.beacon_modules, round);

        ui.add_space(6.0);
        ui.strong("Power");
        ui.label(summary.power.machines_label());
        ui.label(summary.power.beacons_label());
        ui.label(summary.power.consumption_label());
        if let Some(production) = summary.power.production_label() {
            ui.label(production);
        }
    }
}

fn section(ui: &mut egui::Ui, painting: &mut Painting, title: &str, entries: &[Entry], round: bool) {
    ui.add_space(6.0);
    ui.strong(title);
    if entries.is_empty() {
        ui.label("None");
        return;
    }
    egui::Grid::new(title).num_columns(3).show(ui, |ui| {
        for entry in entries {
            let data = painting.data;
            let layers = match entry.icon {
                EntryIcon::Assembler(pair) => pair.icon_layers(data),
                EntryIcon::Beacon(pair) => pair.icon_layers(data),
                EntryIcon::Module(pair) => pair.icon_layers(data),
            };
            painting.layers(ui, Some(layers));
            ui.label(&entry.name);
            let count = building_quantity_to_text(entry.count, round);
            ui.label(RichText::new(count).strong());
            ui.end_row();
        }
    });
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn collect_texts(shape: &egui::Shape, texts: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(text) => texts.push(text.galley.text().to_string()),
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect_texts(s, texts)),
            _ => {}
        }
    }

    fn drawn(window: &mut SelectionWindow, data: &DataCache, ctx: &egui::Context) -> Vec<String> {
        let mut textures = IconTextures::new(PathBuf::new());
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            window.show(ui.ctx(), data, &mut textures);
        });
        output.textures_delta.clear();
        let mut texts = Vec::new();
        for clipped in output.shapes {
            collect_texts(&clipped.shape, &mut texts);
        }
        texts
    }

    #[test]
    fn no_recipe_nodes_shows_the_notice_instead_of_the_sections() {
        let data = DataCache::new(true);
        let mut window = SelectionWindow::open(&Graph::new(), &data, &[], true);
        let ctx = egui::Context::default();
        drawn(&mut window, &data, &ctx);
        let texts = drawn(&mut window, &data, &ctx);
        for text in ["Selection summary:", NONE_SELECTED, "Close"] {
            assert!(texts.iter().any(|t| t == text), "{text} is not drawn: {texts:?}");
        }
        assert!(!texts.iter().any(|t| t == "Machines"));
    }

    #[test]
    fn empty_sections_say_none() {
        let summary = SelectionSummary {
            round: false,
            recipe_nodes: 1,
            machines: Vec::new(),
            modules: Vec::new(),
            beacons: Vec::new(),
            beacon_modules: Vec::new(),
            power: Default::default(),
        };
        let data = DataCache::new(true);
        let mut window = SelectionWindow { summary };
        let ctx = egui::Context::default();
        drawn(&mut window, &data, &ctx);
        let texts = drawn(&mut window, &data, &ctx);
        let wanted = [
            "Machines",
            "Modules",
            "Beacons (N per machine)",
            "Beacon modules",
            "Power",
            "Machines: 0 W",
            "Beacons: 0 W",
            "Total consumption: 0 W",
        ];
        for text in wanted {
            assert!(texts.iter().any(|t| t == text), "{text} is not drawn: {texts:?}");
        }
        assert_eq!(texts.iter().filter(|t| *t == "None").count(), 4);
        assert!(!texts.iter().any(|t| t == NONE_SELECTED || t.starts_with("Production")));
    }
}
