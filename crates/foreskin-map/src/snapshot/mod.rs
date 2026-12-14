//! The model of a loaded map. Ids index the `Vec`s of one snapshot.

mod entity;
mod prototype;
mod query;

use std::collections::BTreeMap;
use std::ops::Range;

use serde::{Deserialize, Serialize};

pub use entity::{Entity, EntityDetails, Priority, UndergroundKind};
pub use prototype::{BeaconPrototype, Color, EntityPrototype, InserterPrototype, PolePrototype, TilePrototype};
pub use query::SurfaceGroup;

use crate::geometry::ChunkPosition;

/// Index into [`MapSnapshot::surfaces`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SurfaceId(pub u32);

/// Index into [`Surface::entities`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EntityId(pub u32);

/// Index into the entity prototype table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PrototypeId(pub u32);

/// Index into the tile palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TileId(pub u16);

/// The charted world of a save.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapSnapshot {
    /// Active mods and their versions; `base` is the game version.
    pub mods: BTreeMap<String, String>,
    /// Surfaces with something charted, by game surface index.
    pub surfaces: Vec<Surface>,
    /// Sorted by name.
    prototypes: Vec<EntityPrototype>,
    /// Sorted by name.
    tiles: Vec<TilePrototype>,
}

impl MapSnapshot {
    /// Both tables must be sorted by name.
    ///
    /// Tests and callers outside the crate build snapshots with it.
    pub fn new(
        mods: BTreeMap<String, String>,
        surfaces: Vec<Surface>,
        prototypes: Vec<EntityPrototype>,
        tiles: Vec<TilePrototype>,
    ) -> Self {
        Self {
            mods,
            surfaces,
            prototypes,
            tiles,
        }
    }
}

/// A Space Exploration zone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Zone {
    pub name: String,
    /// `planet`, `moon`, `orbit`, `asteroid-belt`, ...
    pub kind: String,
    pub index: u32,
    pub parent_index: Option<u32>,
    pub parent_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Surface {
    /// `LuaSurface.index`.
    pub game_index: u32,
    pub name: String,
    /// Zone name, platform name or surface name.
    pub label: String,
    pub zone: Option<Zone>,
    /// Charted chunks, sorted by [`ChunkPosition::key`].
    pub chunks: Vec<Chunk>,
    /// Grouped by chunk, in chunk order.
    pub entities: Vec<Entity>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chunk {
    pub position: ChunkPosition,
    /// Run-length encoded, row-major, 32x32 tiles in total.
    pub tiles: Vec<TileRun>,
    /// The entities of [`Surface::entities`] positioned in this chunk.
    pub entities: Range<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileRun {
    pub tile: TileId,
    pub count: u16,
}
