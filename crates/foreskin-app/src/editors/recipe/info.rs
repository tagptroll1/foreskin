//! The texts about the selected assembler and beacon (`UpdateAssemblerInfo`,
//! `UpdateBeaconInfo`).

use foreskin_data::model::{DataObject, EntityKind};
use foreskin_graph::nodes::NodeId;
use foreskin_graph::session::{Session, double_to_string};

use super::recipe_node;
use crate::canvas::tooltips::energy;
use crate::editors::number::{percent, trimmed};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssemblerInfo {
    pub rate_label: String,
    pub title: String,
    pub energy_percent: String,
    pub energy: String,
    /// Speed, productivity and quality are only shown for assemblers, miners and pumps.
    pub effects: Option<Effects>,
    pub pollution: String,
    /// Generators only.
    pub temperature: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Effects {
    pub speed_percent: String,
    pub speed: String,
    pub productivity_percent: String,
    pub pollution_percent: String,
    pub quality_percent: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeaconInfo {
    pub title: String,
    pub energy: String,
    pub module_slots: String,
    pub efficiency: String,
    pub total_energy: String,
    pub total_beacons: String,
}

pub fn assembler_info(session: &Session, id: NodeId) -> Option<AssemblerInfo> {
    let node = recipe_node(session, id)?;
    let (graph, data) = (session.graph(), session.data());
    let assembler = &data[node.assembler()];
    let rate = graph.rate_unit.multiplier();
    let rate_name = graph.rate_unit.name();

    let effects = matches!(
        assembler.kind,
        EntityKind::Assembler | EntityKind::Miner | EntityKind::OffshorePump
    )
    .then(|| {
        let crafts = node.total_crafts(data, rate);
        let crafts = trimmed(crafts, if crafts < 1.0 { 4 } else { 1 });
        Effects {
            speed_percent: percent(node.speed_multiplier(data, rate)),
            speed: format!(
                "{} ({crafts} crafts / {rate_name})",
                trimmed(node.assembler_speed(data, rate), 2)
            ),
            productivity_percent: percent(node.productivity_bonus(data)),
            pollution_percent: percent(node.pollution_multiplier(data)),
            quality_percent: percent(node.quality_multiplier(data)),
        }
    });

    let mut energy_percent = percent(node.consumption_multiplier(data));
    let mut used = energy(node.assembler_energy_consumption(data), "W");
    if assembler.is_burner() && node.fuel().is_some() {
        let fuel = double_to_string(node.total_assembler_fuel_consumption(data, rate));
        used = format!("{used} ({fuel} fuel / {rate_name})");
    }

    let mut temperature = None;
    if assembler.kind == EntityKind::Generator {
        let degrees = |value: f64| trimmed(value, 1);
        let min = node.generator_minimum_temperature(data).unwrap_or(0.0);
        let max = node.generator_maximum_temperature(data).unwrap_or(f64::INFINITY);
        let optimal = degrees(assembler.operation_temperature);
        temperature = Some(if max.is_infinite() {
            format!("min {}°c  (optimal: {optimal}°c)", degrees(min))
        } else {
            format!("{}-{}°c  (optimal: {optimal}°c)", degrees(min), degrees(max))
        });
        let average = graph.generator_average_temperature(data, id).unwrap_or(0.0);
        used = energy(node.generator_electrical_production(data, average), "W");
        energy_percent = percent(node.generator_effectivity(data, average).unwrap_or(1.0));
    }

    Some(AssemblerInfo {
        rate_label: format!("# of {}:", assembler.kind.type_name(true)),
        title: format!("{}: {}", assembler.kind.type_name(false), assembler.friendly_name()),
        energy_percent,
        energy: used,
        effects,
        pollution: format!("{} / min", trimmed(node.assembler_pollution_production() * 60.0, 2)),
        temperature,
    })
}

pub fn beacon_info(session: &Session, id: NodeId) -> Option<BeaconInfo> {
    let node = recipe_node(session, id)?;
    let data = session.data();
    let selected = node.beacon()?;
    let entity = &data[selected.beacon];
    let actual = session.graph().actual_set_value(data, id);
    let level = data[selected.quality].level;
    let efficiency = entity
        .beacon()
        .map_or(0.0, |beacon| beacon.effectivity(level, node.beacon_count()));
    Some(BeaconInfo {
        title: format!("Beacon: {}", entity.friendly_name()),
        energy: energy(node.beacon_energy_consumption(data), "W"),
        module_slots: entity.module_slots.to_string(),
        efficiency: percent(efficiency),
        total_energy: energy(node.total_beacon_electrical_consumption(data, actual), "W"),
        total_beacons: node.total_beacons(actual).to_string(),
    })
}
