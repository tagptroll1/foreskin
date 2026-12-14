//! The JSON the mod writes. Lua numbers are doubles, so whole numbers are read as `f64`.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::geometry::{BoundingBox, Position};
use crate::snapshot::{Priority, UndergroundKind};

/// `index.json`. The mod omits empty lists, which Lua cannot tell from empty objects.
#[derive(Debug, Deserialize)]
pub struct Index {
    pub mods: BTreeMap<String, String>,
    #[serde(default)]
    pub surfaces: Vec<Surface>,
    #[serde(default)]
    pub entities: BTreeMap<String, EntityPrototype>,
    #[serde(default)]
    pub tiles: BTreeMap<String, TilePrototype>,
}

#[derive(Debug, Deserialize)]
pub struct Surface {
    pub index: f64,
    pub name: String,
    pub platform_name: Option<String>,
    pub zone: Option<Zone>,
    /// The palette the surface's chunks index.
    #[serde(default)]
    pub tiles: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct Zone {
    pub name: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    pub index: f64,
    pub parent_index: Option<f64>,
    pub parent_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct EntityPrototype {
    #[serde(rename = "type")]
    pub kind: String,
    pub tile_width: f64,
    pub tile_height: f64,
    pub collision_box: BoundingBox,
    pub map_color: Option<Color>,
    pub belt_speed: Option<f64>,
    pub max_underground_distance: Option<f64>,
    pub rotation_speed: Option<f64>,
    pub extension_speed: Option<f64>,
    #[serde(default)]
    pub bulk: bool,
    pub inserter_pickup_position: Option<Position>,
    pub inserter_drop_position: Option<Position>,
    pub supply_area_distance: Option<f64>,
    pub max_wire_distance: Option<f64>,
    pub module_slots: Option<f64>,
    pub distribution_effectivity: Option<f64>,
    #[serde(default)]
    pub electric: bool,
}

#[derive(Debug, Deserialize)]
pub struct TilePrototype {
    pub map_color: Option<Color>,
}

/// Components from 0 to 1, or from 0 to 255.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Color {
    #[serde(default)]
    pub r: f64,
    #[serde(default)]
    pub g: f64,
    #[serde(default)]
    pub b: f64,
    pub a: Option<f64>,
}

/// A line of `surface-<index>.jsonl`.
#[derive(Debug, Deserialize)]
pub struct Chunk {
    pub x: f64,
    pub y: f64,
    /// `[palette index, count]`.
    pub tiles: Vec<(f64, f64)>,
    #[serde(default)]
    pub entities: Vec<Entity>,
}

#[derive(Debug, Deserialize)]
pub struct Entity {
    pub name: String,
    pub position: Position,
    #[serde(default)]
    pub direction: f64,
    pub recipe: Option<String>,
    pub belt_to_ground_type: Option<UndergroundKind>,
    pub splitter_input_priority: Option<Priority>,
    pub splitter_output_priority: Option<Priority>,
    pub splitter_filter: Option<String>,
    pub pickup_position: Option<Position>,
    pub drop_position: Option<Position>,
    pub inserter_stack_size_override: Option<f64>,
    pub amount: Option<f64>,
}
