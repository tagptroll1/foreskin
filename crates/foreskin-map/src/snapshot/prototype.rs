//! What the game says about each entity and tile kind on the map.

use serde::{Deserialize, Serialize};

use crate::geometry::{BoundingBox, Position};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntityPrototype {
    pub name: String,
    /// The prototype type, e.g. `transport-belt`.
    pub kind: String,
    /// Size when facing north.
    pub tile_width: u32,
    pub tile_height: u32,
    pub collision_box: BoundingBox,
    pub map_color: Option<Color>,
    /// Tiles per tick, for belt-like entities.
    pub belt_speed: Option<f64>,
    pub inserter: Option<InserterPrototype>,
    pub max_underground_distance: Option<u32>,
    /// Set for beacons.
    #[serde(default)]
    pub beacon: Option<BeaconPrototype>,
    /// Set for electric poles.
    #[serde(default)]
    pub pole: Option<PolePrototype>,
    /// Whether the entity has an electric energy source.
    #[serde(default)]
    pub electric: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BeaconPrototype {
    /// Tiles from the edge of the beacon, at normal quality.
    pub supply_area_distance: f64,
    pub module_slots: u32,
    pub distribution_effectivity: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PolePrototype {
    /// Tiles from the edge of the pole, at normal quality.
    pub supply_area_distance: f64,
    pub max_wire_distance: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct InserterPrototype {
    /// Turns per tick, at normal quality.
    pub rotation_speed: f64,
    /// Tiles per tick, at normal quality.
    pub extension_speed: f64,
    pub bulk: bool,
    /// Default pickup point relative to the inserter, facing north.
    pub pickup_offset: Position,
    /// Default drop point relative to the inserter, facing north.
    pub drop_offset: Position,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TilePrototype {
    pub name: String,
    pub map_color: Option<Color>,
}
