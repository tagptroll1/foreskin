//! The graph summary (`Forms/GraphSummaryForm.cs`): what a graph builds, burns and moves,
//! gathered into tables. The window only draws them.

mod buildings;
mod items;
mod key_nodes;
mod selection;
mod table;

#[cfg(test)]
mod tests;

use foreskin_data::model::DataCache;

use crate::graph::Graph;
use crate::nodes::NodeKind;
use crate::session::{double_to_energy, double_to_string};

pub use items::item_flows;
pub use selection::{Entry, EntryIcon, Power, SelectionSummary, summarize_selection};
pub use table::{Cell, ItemFilter, ItemFlow, KeyNodeFilter, NodeClass, Row, RowIcon, Table, TableKind, export_text};

#[derive(Debug, Clone)]
pub struct Summary {
    /// `GetRateName`: "1 sec", "5 min", ...
    pub rate_name: String,
    pub assemblers: Table,
    pub miners: Table,
    pub power: Table,
    pub beacons: Table,
    pub items: Table,
    pub fluids: Table,
    pub key_nodes: Table,
    /// Recipe nodes' assemblers, each rounded up.
    pub building_total: f64,
    pub beacon_total: f64,
    /// Watts.
    pub power_consumption: f64,
    pub power_production: f64,
}

impl Summary {
    pub fn building_count_label(&self) -> String {
        format!("#Buildings: {}", double_to_string(self.building_total))
    }

    pub fn beacon_count_label(&self) -> String {
        format!("#Beacons: {}", double_to_string(self.beacon_total))
    }

    pub fn power_consumption_label(&self) -> String {
        format!("Power Consumption: {}", double_to_energy(self.power_consumption, "W"))
    }

    pub fn power_production_label(&self) -> String {
        format!("Power Production: {}", double_to_energy(self.power_production, "W"))
    }

    /// Only shown when the graph both consumes and produces power.
    pub fn power_net_label(&self) -> Option<String> {
        if self.power_consumption <= 0.0 || self.power_production <= 0.0 {
            return None;
        }
        let net = self.power_production - self.power_consumption;
        Some(format!("Net Power: {}", double_to_energy(net, "W")))
    }

    /// The title of the Items/Fluids tab.
    pub fn items_tab_title(&self) -> String {
        format!("Items/Fluids ( per {})", self.rate_name)
    }

    /// The four building lists as CSV text, with the rows that contain `filter`.
    pub fn buildings_text(&self, filter: &str) -> String {
        let mut sections = Vec::new();
        for table in [&self.assemblers, &self.miners, &self.power, &self.beacons] {
            sections.push((table.kind(), table.filter_text(filter)));
        }
        export_text(&sections, &self.rate_name)
    }

    pub fn items_text(&self, filter: &ItemFilter) -> String {
        let sections = [
            (TableKind::Items, self.items.filter_items(filter)),
            (TableKind::Fluids, self.fluids.filter_items(filter)),
        ];
        export_text(&sections, &self.rate_name)
    }

    pub fn key_nodes_text(&self, filter: &KeyNodeFilter) -> String {
        let sections = [(TableKind::KeyNodes, self.key_nodes.filter_key_nodes(filter))];
        export_text(&sections, &self.rate_name)
    }
}

/// Reads the solved graph.
pub fn summarize(graph: &Graph, data: &DataCache) -> Summary {
    let (mut building_total, mut beacon_total) = (0.0, 0.0);
    let (mut power_consumption, mut power_production) = (0.0, 0.0);
    for node in graph.nodes() {
        if !matches!(node.kind(), NodeKind::Recipe(_)) {
            continue;
        }
        let Some(figures) = graph.recipe_totals(data, node.id()) else {
            continue;
        };
        building_total += graph.actual_set_value(data, node.id()).ceil();
        beacon_total += f64::from(figures.beacons);
        power_consumption += figures.assembler_electrical_consumption + figures.beacon_electrical_consumption;
        power_production += figures.generator_electrical_production;
    }

    let tables = buildings::building_tables(graph, data);
    Summary {
        rate_name: graph.rate_unit.name().to_string(),
        assemblers: tables.assemblers,
        miners: tables.miners,
        power: tables.power,
        beacons: tables.beacons,
        items: items::item_table(graph, data, false),
        fluids: items::item_table(graph, data, true),
        key_nodes: key_nodes::key_node_table(graph, data),
        building_total,
        beacon_total,
        power_consumption,
        power_production,
    }
}
