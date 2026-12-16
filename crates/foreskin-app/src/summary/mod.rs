//! The graph summary window (`GraphSummaryForm`): what the graph builds, burns and moves. The
//! numbers come from `foreskin_graph::summary`; this draws them.

mod selection;
mod table_view;

use eframe::egui;
use foreskin_data::model::DataCache;
use foreskin_graph::graph::Graph;
use foreskin_graph::summary::{ItemFilter, KeyNodeFilter, Summary, summarize};
use table_view::Painting;

use crate::icons::IconTextures;

pub use selection::SelectionWindow;

const SIZE: egui::Vec2 = egui::vec2(780.0, 560.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Buildings,
    Items,
    KeyNodes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BuildingTab {
    Assemblers,
    Miners,
    Power,
    Beacons,
}

const BUILDING_TABS: [(BuildingTab, &str); 4] = [
    (BuildingTab::Assemblers, "Assemblers"),
    (BuildingTab::Miners, "Miners"),
    (BuildingTab::Power, "Power"),
    (BuildingTab::Beacons, "Beacons"),
];

pub struct SummaryWindow {
    summary: Summary,
    tab: Tab,
    building_tab: BuildingTab,
    fluids: bool,
    buildings_filter: String,
    items: ItemFilter,
    key_nodes: KeyNodeFilter,
}

impl SummaryWindow {
    /// `GraphSummaryButton_Click`: reads the graph as it is now.
    pub fn open(graph: &Graph, data: &DataCache) -> Self {
        Self {
            summary: summarize(graph, data),
            tab: Tab::Buildings,
            building_tab: BuildingTab::Assemblers,
            fluids: false,
            buildings_filter: String::new(),
            items: ItemFilter::default(),
            key_nodes: KeyNodeFilter::default(),
        }
    }

    /// Shows the window; true when it was closed.
    pub fn show(&mut self, ctx: &egui::Context, data: &DataCache, textures: &mut IconTextures) -> bool {
        let mut close = false;
        let mut painting = Painting { data, textures };
        let response = egui::Modal::new(egui::Id::unique("graph-summary")).show(ctx, |ui| {
            ui.set_min_size(SIZE);
            ui.set_max_size(SIZE);
            ui.strong("Factory summary:");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Buildings, "Buildings");
                let items = self.summary.items_tab_title();
                ui.selectable_value(&mut self.tab, Tab::Items, items);
                ui.selectable_value(&mut self.tab, Tab::KeyNodes, "Key Nodes");
            });
            ui.separator();
            match self.tab {
                Tab::Buildings => self.buildings(ui, &mut painting),
                Tab::Items => self.items(ui, &mut painting),
                Tab::KeyNodes => self.key_nodes(ui, &mut painting),
            }
            ui.separator();
            close = ui.button("Close").clicked();
        });
        close || response.should_close()
    }

    fn buildings(&mut self, ui: &mut egui::Ui, painting: &mut Painting) {
        ui.horizontal(|ui| {
            ui.label("Filter:");
            ui.text_edit_singleline(&mut self.buildings_filter);
        });
        ui.horizontal(|ui| {
            for (tab, title) in BUILDING_TABS {
                ui.selectable_value(&mut self.building_tab, tab, title);
            }
        });
        let summary = &mut self.summary;
        let table = match self.building_tab {
            BuildingTab::Assemblers => &mut summary.assemblers,
            BuildingTab::Miners => &mut summary.miners,
            BuildingTab::Power => &mut summary.power,
            BuildingTab::Beacons => &mut summary.beacons,
        };
        let rows = table.filter_text(&self.buildings_filter);
        let clicked = table_view::show(ui, "buildings", table, &rows, painting);
        if let Some(column) = clicked {
            table.sort_by_column(column);
        }

        ui.horizontal(|ui| {
            ui.label(self.summary.building_count_label());
            ui.label(self.summary.beacon_count_label());
        });
        ui.horizontal(|ui| {
            ui.label(self.summary.power_consumption_label());
            ui.label(self.summary.power_production_label());
            if let Some(net) = self.summary.power_net_label() {
                ui.label(net);
            }
        });
        if ui.button("Copy as text").clicked() {
            let text = self.summary.buildings_text(&self.buildings_filter);
            ui.ctx().copy_text(text);
        }
    }

    fn items(&mut self, ui: &mut egui::Ui, painting: &mut Painting) {
        ui.horizontal(|ui| {
            ui.label("Filter:");
            ui.text_edit_singleline(&mut self.items.text);
        });
        ui.horizontal_wrapped(|ui| {
            let filter = &mut self.items;
            ui.checkbox(&mut filter.input, "Input");
            ui.checkbox(&mut filter.input_unlinked, "Input (unlinked)");
            ui.checkbox(&mut filter.output, "Output");
            ui.checkbox(&mut filter.output_unlinked, "Output (unlinked)");
            ui.checkbox(&mut filter.output_overproduced, "Output (overproduced)");
            ui.checkbox(&mut filter.production, "Production");
            ui.checkbox(&mut filter.consumption, "Consumption");
        });
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.fluids, false, "Items");
            ui.selectable_value(&mut self.fluids, true, "Fluids");
        });
        let table = if self.fluids {
            &mut self.summary.fluids
        } else {
            &mut self.summary.items
        };
        let rows = table.filter_items(&self.items);
        let clicked = table_view::show(ui, "items", table, &rows, painting);
        if let Some(column) = clicked {
            table.sort_by_column(column);
        }
        if ui.button("Copy as text").clicked() {
            let text = self.summary.items_text(&self.items);
            ui.ctx().copy_text(text);
        }
    }

    fn key_nodes(&mut self, ui: &mut egui::Ui, painting: &mut Painting) {
        ui.horizontal(|ui| {
            ui.label("Filter:");
            ui.text_edit_singleline(&mut self.key_nodes.text);
        });
        ui.horizontal_wrapped(|ui| {
            let filter = &mut self.key_nodes;
            ui.checkbox(&mut filter.suppliers, "Supplier Nodes");
            ui.checkbox(&mut filter.consumers, "Consumer Nodes");
            ui.checkbox(&mut filter.passthrough, "Passthrough Nodes");
            ui.checkbox(&mut filter.recipes, "Recipe Nodes");
        });
        let table = &mut self.summary.key_nodes;
        let rows = table.filter_key_nodes(&self.key_nodes);
        let clicked = table_view::show(ui, "key-nodes", table, &rows, painting);
        if let Some(column) = clicked {
            table.sort_by_column(column);
        }
        if ui.button("Copy as text").clicked() {
            let text = self.summary.key_nodes_text(&self.key_nodes);
            ui.ctx().copy_text(text);
        }
    }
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

    /// The texts drawn by one frame of the window.
    fn drawn(window: &mut SummaryWindow, data: &DataCache, ctx: &egui::Context) -> Vec<String> {
        let mut textures = IconTextures::new(PathBuf::new());
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            window.show(ui.ctx(), data, &mut textures);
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
    fn the_window_shows_the_c_texts() {
        let data = DataCache::new(true);
        let mut window = SummaryWindow::open(&Graph::new(), &data);
        let ctx = egui::Context::default();
        drawn(&mut window, &data, &ctx);
        let texts = drawn(&mut window, &data, &ctx);

        let wanted = [
            "Factory summary:",
            "Buildings",
            "Items/Fluids ( per 1 sec)",
            "Key Nodes",
            "Filter:",
            "Assemblers",
            "Miners",
            "Power",
            "Beacons",
            "#Buildings: 0",
            "#Beacons: 0",
            "Power Consumption: 0 W",
            "Power Production: 0 W",
            "Copy as text",
            "Close",
        ];
        for text in wanted {
            assert!(texts.iter().any(|t| t == text), "{text} is not drawn: {texts:?}");
        }
        assert!(!texts.iter().any(|t| t.starts_with("Net Power")));
    }

    #[test]
    fn the_tabs_have_the_c_check_boxes() {
        let data = DataCache::new(true);
        let mut window = SummaryWindow::open(&Graph::new(), &data);
        let ctx = egui::Context::default();

        window.tab = Tab::Items;
        drawn(&mut window, &data, &ctx);
        let texts = drawn(&mut window, &data, &ctx);
        let items = [
            "Input",
            "Input (unlinked)",
            "Output (overproduced)",
            "Production",
            "Items",
            "Fluids",
            "Item",
            "In (x link)",
            "Overprod.",
            "Consumed",
        ];
        for text in items {
            assert!(texts.iter().any(|t| t == text), "{text} is not drawn: {texts:?}");
        }

        window.tab = Tab::KeyNodes;
        drawn(&mut window, &data, &ctx);
        let texts = drawn(&mut window, &data, &ctx);
        let key_nodes = [
            "Supplier Nodes",
            "Consumer Nodes",
            "Passthrough Nodes",
            "Recipe Nodes",
            "Node Type",
        ];
        for text in key_nodes {
            assert!(texts.iter().any(|t| t == text), "{text} is not drawn: {texts:?}");
        }
    }
}
