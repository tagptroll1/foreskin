//! Builders shared by the tests.

use std::collections::BTreeMap;

use foreskin_map::geometry::TilePosition;
use foreskin_map::plan::{PlanDirection, PlanId, PlannedEntity};

use crate::model::{PrototypeFacts, Repeat, Template};

pub fn entity(id: u32, name: &str, x: i32, y: i32, size: (u32, u32)) -> PlannedEntity {
    PlannedEntity {
        id: PlanId(id),
        name: name.into(),
        position: TilePosition::new(x, y),
        direction: PlanDirection::North,
        recipe: None,
        size,
        settings: None,
    }
}

pub fn assembler(id: u32, x: i32, y: i32, recipe: &str) -> PlannedEntity {
    PlannedEntity {
        recipe: Some(recipe.into()),
        ..entity(id, "assembling-machine-2", x, y, (3, 3))
    }
}

pub fn crafter_facts() -> PrototypeFacts {
    PrototypeFacts {
        kind: "assembling-machine".into(),
        electric: true,
        module_slots: Some(2),
        ..PrototypeFacts::default()
    }
}

pub fn beacon_facts(supply: f64) -> PrototypeFacts {
    PrototypeFacts {
        kind: "beacon".into(),
        electric: true,
        beacon_supply_distance: Some(supply),
        module_slots: Some(2),
        ..PrototypeFacts::default()
    }
}

pub fn pole_facts(supply: f64, wire: f64) -> PrototypeFacts {
    PrototypeFacts {
        kind: "electric-pole".into(),
        pole_supply_distance: Some(supply),
        pole_wire_distance: Some(wire),
        ..PrototypeFacts::default()
    }
}

pub fn template(name: &str, entities: Vec<PlannedEntity>, repeat: Option<Repeat>) -> Template {
    let prototypes = BTreeMap::from([
        ("assembling-machine-2".to_string(), crafter_facts()),
        ("beacon".to_string(), beacon_facts(3.0)),
        ("long-beacon".to_string(), beacon_facts(18.0)),
        ("substation".to_string(), pole_facts(9.0, 18.0)),
    ]);
    Template {
        name: name.into(),
        entities,
        prototypes,
        repeat,
    }
}
