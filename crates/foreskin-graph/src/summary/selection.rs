//! A shopping list for part of a graph: machines, modules and beacons of some nodes. New in
//! this port (Foreman 2.0 has no such entry).
//!
//! Every machine of a node with a beacon gets its own `beacon_count()` beacons; nothing is
//! shared between machines.

use std::collections::HashMap;
use std::hash::Hash;

use foreskin_data::model::DataCache;

use crate::graph::Graph;
use crate::nodes::{NodeId, NodeKind};
use crate::quality::{AssemblerQualityPair, BeaconQualityPair, ModuleQualityPair};
use crate::session::double_to_energy;

/// What a row draws as its icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryIcon {
    Assembler(AssemblerQualityPair),
    Beacon(BeaconQualityPair),
    Module(ModuleQualityPair),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub icon: EntryIcon,
    /// With the quality, unless it is the default one.
    pub name: String,
    pub count: f64,
}

/// Watts, summed from `Graph::recipe_totals` like the graph summary does.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Power {
    pub machines: f64,
    pub beacons: f64,
    pub production: f64,
}

impl Power {
    pub fn consumption(&self) -> f64 {
        self.machines + self.beacons
    }

    pub fn machines_label(&self) -> String {
        format!("Machines: {}", double_to_energy(self.machines, "W"))
    }

    pub fn beacons_label(&self) -> String {
        format!("Beacons: {}", double_to_energy(self.beacons, "W"))
    }

    pub fn consumption_label(&self) -> String {
        format!("Total consumption: {}", double_to_energy(self.consumption(), "W"))
    }

    /// Only shown when something produces power.
    pub fn production_label(&self) -> Option<String> {
        (self.production > 0.0).then(|| format!("Production: {}", double_to_energy(self.production, "W")))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SelectionSummary {
    /// The round assembler count setting the counts were made with.
    pub round: bool,
    /// How many of the nodes were recipe nodes.
    pub recipe_nodes: usize,
    pub machines: Vec<Entry>,
    pub modules: Vec<Entry>,
    pub beacons: Vec<Entry>,
    pub beacon_modules: Vec<Entry>,
    pub power: Power,
}

impl SelectionSummary {
    pub fn is_empty(&self) -> bool {
        self.recipe_nodes == 0
    }
}

/// Running sums per object.
struct Tally<P> {
    counts: HashMap<P, f64>,
}

impl<P: Copy + Eq + Hash> Tally<P> {
    fn new() -> Self {
        Self { counts: HashMap::new() }
    }

    fn add(&mut self, pair: P, value: f64) {
        *self.counts.entry(pair).or_default() += value;
    }

    /// Largest count first, then by name.
    fn entries(self, icon: impl Fn(P) -> EntryIcon, name: impl Fn(P) -> String) -> Vec<Entry> {
        let mut entries: Vec<Entry> = self
            .counts
            .into_iter()
            .map(|(pair, count)| Entry {
                icon: icon(pair),
                name: name(pair),
                count,
            })
            .collect();
        entries.sort_by(|a, b| b.count.total_cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
        entries
    }
}

/// Counts what the recipe nodes among `ids` need. `round` is the round assembler count
/// setting: machines (and the beacons of a node) are then whole numbers, rounded up.
pub fn summarize_selection(graph: &Graph, data: &DataCache, ids: &[NodeId], round: bool) -> SelectionSummary {
    let up = |value: f64| if round { value.ceil() } else { value };
    let mut machines = Tally::new();
    let mut modules = Tally::new();
    let mut beacons = Tally::new();
    let mut beacon_modules = Tally::new();
    let mut power = Power::default();
    let mut recipe_nodes = 0;

    for &id in ids {
        let Some(node) = graph.node(id) else {
            continue;
        };
        let NodeKind::Recipe(recipe) = node.kind() else {
            continue;
        };
        recipe_nodes += 1;
        let count = up(graph.actual_set_value(data, id));
        machines.add(recipe.selected_assembler(), count);
        for &module in recipe.assembler_modules() {
            modules.add(module, count);
        }
        if let Some(beacon) = recipe.beacon() {
            let per_node = up(count * recipe.beacon_count());
            beacons.add(beacon, per_node);
            for &module in recipe.beacon_modules() {
                beacon_modules.add(module, per_node);
            }
        }
        if let Some(figures) = graph.recipe_totals(data, id) {
            power.machines += figures.assembler_electrical_consumption;
            power.beacons += figures.beacon_electrical_consumption;
            power.production += figures.generator_electrical_production;
        }
    }

    let module_icon = EntryIcon::Module;
    let module_name = |pair: ModuleQualityPair| pair.friendly_name(data);
    SelectionSummary {
        round,
        recipe_nodes,
        machines: machines.entries(EntryIcon::Assembler, |pair| pair.friendly_name(data)),
        modules: modules.entries(module_icon, module_name),
        beacons: beacons.entries(EntryIcon::Beacon, |pair| pair.friendly_name(data)),
        beacon_modules: beacon_modules.entries(module_icon, module_name),
        power,
    }
}

#[cfg(test)]
mod tests;
