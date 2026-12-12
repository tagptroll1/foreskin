//! The `.fmap` file: `{"version": 1, "save_ref": ..., "surfaces": ...}`. Fields a later
//! version adds are ignored on read; a file of a later version number is refused.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::model::Plan;

pub const VERSION: u32 = 1;

#[derive(Debug, Error)]
pub enum FileError {
    #[error("not a plan file: {0}")]
    Json(#[from] serde_json::Error),
    #[error("plan file version {0} is newer than this program reads")]
    Version(u32),
}

#[derive(Deserialize)]
struct Header {
    version: u32,
}

#[derive(Serialize)]
struct Written<'a> {
    version: u32,
    #[serde(flatten)]
    plan: &'a Plan,
}

pub fn to_json(plan: &Plan) -> Result<String, FileError> {
    let written = Written { version: VERSION, plan };
    Ok(serde_json::to_string_pretty(&written)?)
}

pub fn from_json(json: &str) -> Result<Plan, FileError> {
    let header: Header = serde_json::from_str(json)?;
    if header.version != VERSION {
        return Err(FileError::Version(header.version));
    }
    Ok(serde_json::from_str(json)?)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::super::model::{PlanDirection, PlanId, PlannedEntity, SaveRef};
    use super::super::testing::at;
    use super::*;

    fn plan() -> Plan {
        let mut plan = Plan {
            save_ref: Some(SaveRef::of(Path::new("/saves/base.zip"))),
            ..Plan::default()
        };
        let surface = plan.surfaces.entry("Nauvis Orbit".into()).or_default();
        surface.entities.push(PlannedEntity {
            id: PlanId(3),
            name: "assembling-machine-2".into(),
            position: at(-4, 7),
            direction: PlanDirection::West,
            recipe: Some("iron-gear-wheel".into()),
            size: (3, 3),
            settings: None,
        });
        plan
    }

    #[test]
    fn round_trip_writes_version_1() {
        let json = to_json(&plan()).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["version"], 1);
        assert_eq!(value["save_ref"]["name"], "base.zip");
        assert_eq!(value["surfaces"]["Nauvis Orbit"]["entities"][0]["direction"], "west");
        assert_eq!(from_json(&json).unwrap(), plan());
        let empty = to_json(&Plan::default()).unwrap();
        assert_eq!(from_json(&empty).unwrap(), Plan::default());
    }

    #[test]
    fn blocks_and_links_survive_the_round_trip() {
        use super::super::block::{Block, BlockId, Flow, LinkTarget, Marker, PlanLink, Port, PortKind, PortRef};

        let mut plan = plan();
        let surface = plan.surfaces.get_mut("Nauvis Orbit").unwrap();
        let port = |kind, name: &str, slot| Port {
            kind,
            flow: Flow::item(name),
            slot,
        };
        surface.blocks.push(Block {
            id: BlockId(2),
            name: "Assembling machine 2".into(),
            members: vec![PlanId(3)],
            recipe: Some("iron-gear-wheel".into()),
            machine: Some("assembling-machine-2".into()),
            graph_node: Some(14),
            ports: vec![
                port(PortKind::Input, "iron-plate", None),
                port(PortKind::Output, "iron-gear-wheel", Some(5)),
            ],
        });
        let out = PortRef {
            block: BlockId(2),
            port: 1,
        };
        surface.links.push(PlanLink {
            from: out,
            to: LinkTarget::Sink(Marker {
                flow: Flow::item("iron-gear-wheel"),
                position: at(30, -2),
            }),
        });
        let json = to_json(&plan).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["surfaces"]["Nauvis Orbit"]["blocks"][0]["graph_node"], 14);
        assert_eq!(from_json(&json).unwrap(), plan);
    }

    #[test]
    fn splitter_settings_and_underground_kind_survive_the_round_trip() {
        use super::super::block::{BlockId, PortRef};
        use super::super::model::BeltPort;
        use super::super::settings::{Priority, Settings, UndergroundKind};

        let mut plan = plan();
        let surface = plan.surfaces.get_mut("Nauvis Orbit").unwrap();
        let extra = |id: u32, name: &str, settings: Settings| PlannedEntity {
            id: PlanId(id),
            name: name.into(),
            position: at(id as i32, 0),
            direction: PlanDirection::South,
            recipe: None,
            size: (1, 1),
            settings: Some(settings),
        };
        let splitter = Settings::Splitter {
            input_priority: Priority::Left,
            output_priority: Priority::Right,
            filter: Some("iron-plate".into()),
        };
        let output = Settings::Underground {
            kind: UndergroundKind::Output,
        };
        surface.entities.push(extra(10, "splitter", splitter));
        surface.entities.push(extra(11, "underground-belt", output));
        let port = PortRef {
            block: BlockId(2),
            port: 1,
        };
        let belt = PlanId(10);
        surface.belt_ports.push(BeltPort { port, belt });

        let json = to_json(&plan).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        let entities = &value["surfaces"]["Nauvis Orbit"]["entities"];
        assert_eq!(entities[0].get("settings"), None);
        assert_eq!(entities[1]["settings"]["type"], "splitter");
        assert_eq!(entities[1]["settings"]["input_priority"], "left");
        assert_eq!(entities[1]["settings"]["output_priority"], "right");
        assert_eq!(entities[1]["settings"]["filter"], "iron-plate");
        assert_eq!(entities[2]["settings"]["type"], "underground");
        assert_eq!(entities[2]["settings"]["kind"], "output");
        assert_eq!(value["version"], 1);
        assert_eq!(from_json(&json).unwrap(), plan);
    }

    #[test]
    fn an_inserter_hand_size_override_survives_the_round_trip() {
        use super::super::settings::Settings;

        let mut plan = plan();
        let surface = plan.surfaces.get_mut("Nauvis Orbit").unwrap();
        let inserter = |id: u32, hand_size| PlannedEntity {
            id: PlanId(id),
            name: "fast-inserter".into(),
            position: at(id as i32, 0),
            direction: PlanDirection::East,
            recipe: None,
            size: (1, 1),
            settings: Some(Settings::Inserter { hand_size }),
        };
        surface.entities.push(inserter(10, Some(4)));
        surface.entities.push(inserter(11, None));

        let json = to_json(&plan).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        let entities = &value["surfaces"]["Nauvis Orbit"]["entities"];
        assert_eq!(entities[1]["settings"]["type"], "inserter");
        assert_eq!(entities[1]["settings"]["hand_size"], 4);
        assert_eq!(entities[2]["settings"].get("hand_size"), None);
        assert_eq!(from_json(&json).unwrap(), plan);
    }

    #[test]
    fn unknown_fields_are_ignored_and_unknown_names_kept() {
        let json = r#"{"version": 1, "blocks": [1], "surfaces": {"nauvis": {"belts": {},
            "entities": [{"id": 1, "name": "from-another-mod", "position": {"x": 1, "y": 2},
            "direction": "east", "tint": "red"}]}}}"#;
        let plan = from_json(json).unwrap();
        let entity = &plan.entities("nauvis")[0];
        assert_eq!(entity.name, "from-another-mod");
        assert_eq!((entity.size, entity.recipe.clone()), ((1, 1), None));
        assert_eq!(plan.save_ref, None);
    }

    #[test]
    fn other_versions_and_other_files_are_refused() {
        assert!(matches!(from_json(r#"{"version": 2}"#), Err(FileError::Version(2))));
        assert!(matches!(from_json("{}"), Err(FileError::Json(_))));
        assert!(matches!(from_json("junk"), Err(FileError::Json(_))));
    }
}
