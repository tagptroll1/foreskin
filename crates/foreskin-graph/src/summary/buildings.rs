//! The Buildings tab: assemblers, miners, power buildings and beacons
//! (`LoadUnfilteredSelectedAssemblerList`, `LoadUnfilteredBeaconList`).

use std::cmp::Ordering;
use std::collections::HashMap;

use foreskin_data::model::{DataCache, DataObject, EntityId, EntityKind, QualityId};

use super::table::{Cell, Row, RowIcon, Table, TableKind, row_key};
use crate::graph::Graph;
use crate::nodes::{NodeId, NodeKind};
use crate::quality::{AssemblerQualityPair, BeaconQualityPair};
use crate::session::{building_count_text, double_to_energy};

const ASSEMBLERS: &[EntityKind] = &[EntityKind::Assembler];
const MINERS: &[EntityKind] = &[EntityKind::Miner, EntityKind::OffshorePump];
const POWER: &[EntityKind] = &[
    EntityKind::Boiler,
    EntityKind::BurnerGenerator,
    EntityKind::Generator,
    EntityKind::Reactor,
];

pub(super) struct BuildingTables {
    pub assemblers: Table,
    pub miners: Table,
    pub power: Table,
    pub beacons: Table,
}

pub(super) fn building_tables(graph: &Graph, data: &DataCache) -> BuildingTables {
    BuildingTables {
        assemblers: assembler_table(graph, data, TableKind::Assemblers, ASSEMBLERS),
        miners: assembler_table(graph, data, TableKind::Miners, MINERS),
        power: assembler_table(graph, data, TableKind::Power, POWER),
        beacons: beacon_table(graph, data),
    }
}

/// The recipe nodes that have one of the kinds of building selected.
fn recipe_nodes(graph: &Graph, data: &DataCache, kinds: &[EntityKind]) -> Vec<NodeId> {
    let mut ids = Vec::new();
    for node in graph.nodes() {
        if let NodeKind::Recipe(recipe) = node.kind()
            && kinds.contains(&data[recipe.assembler()].kind)
        {
            ids.push(node.id());
        }
    }
    ids
}

fn power_cell(watts: f64) -> Cell {
    if watts == 0.0 {
        return Cell::number("-", watts);
    }
    Cell::number(double_to_energy(watts, "W"), watts)
}

/// Whole buildings of a node: `(int)Math.Ceiling(ActualSetValue)`.
fn ceil_count(graph: &Graph, data: &DataCache, id: NodeId) -> i64 {
    graph.actual_set_value(data, id).ceil() as i64
}

/// Available first, then by name, quality level and quality name.
fn compare_buildings(
    data: &DataCache,
    (a, a_quality): (EntityId, QualityId),
    (b, b_quality): (EntityId, QualityId),
) -> Ordering {
    data.is_entity_available(b)
        .cmp(&data.is_entity_available(a))
        .then_with(|| data[a].friendly_name().cmp(data[b].friendly_name()))
        .then_with(|| data[a_quality].level.cmp(&data[b_quality].level))
        .then_with(|| data[a_quality].friendly_name().cmp(data[b_quality].friendly_name()))
}

fn assembler_table(graph: &Graph, data: &DataCache, kind: TableKind, kinds: &[EntityKind]) -> Table {
    // Per building: count, power of the buildings, power of their beacons.
    let mut totals: HashMap<AssemblerQualityPair, (i64, f64, f64)> = HashMap::new();
    for id in recipe_nodes(graph, data, kinds) {
        let NodeKind::Recipe(recipe) = graph[id].kind() else {
            continue;
        };
        let Some(figures) = graph.recipe_totals(data, id) else {
            continue;
        };
        let entry = totals.entry(recipe.selected_assembler()).or_default();
        entry.0 += ceil_count(graph, data, id);
        entry.1 += figures.generator_electrical_production + figures.assembler_electrical_consumption;
        entry.2 += figures.beacon_electrical_consumption;
    }

    let mut pairs: Vec<AssemblerQualityPair> = totals.keys().copied().collect();
    pairs.sort_by(|a, b| compare_buildings(data, (a.assembler, a.quality), (b.assembler, b.quality)));

    let mut rows = Vec::new();
    for pair in pairs {
        let (count, power, beacon_power) = totals[&pair];
        rows.push(Row {
            key: row_key(data[pair.assembler].name(), data[pair.quality].name()),
            icon: RowIcon::Assembler(pair),
            available: data.is_entity_available(pair.assembler),
            cells: vec![
                Cell::number(building_count_text(count), count as f64),
                Cell::text(pair.friendly_name(data)),
                power_cell(power),
                power_cell(beacon_power),
            ],
            flow: None,
            node: None,
        });
    }
    Table::new(kind, rows)
}

fn beacon_table(graph: &Graph, data: &DataCache) -> Table {
    let mut counts: HashMap<BeaconQualityPair, i64> = HashMap::new();
    for node in graph.nodes() {
        let NodeKind::Recipe(recipe) = node.kind() else {
            continue;
        };
        let (Some(beacon), Some(figures)) = (recipe.beacon(), graph.recipe_totals(data, node.id())) else {
            continue;
        };
        *counts.entry(beacon).or_default() += i64::from(figures.beacons);
    }

    let mut pairs: Vec<BeaconQualityPair> = counts.keys().copied().collect();
    pairs.sort_by(|a, b| compare_buildings(data, (a.beacon, a.quality), (b.beacon, b.quality)));

    let mut rows = Vec::new();
    for pair in pairs {
        let count = counts[&pair];
        let one = data.energy_consumption(pair.beacon, pair.quality) + data[pair.beacon].energy_drain;
        let power = count as f64 * one;
        let power_text = if count == 0 {
            "-".to_string()
        } else {
            double_to_energy(power, "W")
        };
        rows.push(Row {
            key: row_key(data[pair.beacon].name(), data[pair.quality].name()),
            icon: RowIcon::Beacon(pair),
            available: data.is_entity_available(pair.beacon),
            cells: vec![
                Cell::number(count.to_string(), count as f64),
                Cell::text(pair.friendly_name(data)),
                Cell::number(power_text, power),
            ],
            flow: None,
            node: None,
        });
    }
    Table::new(TableKind::Beacons, rows)
}
