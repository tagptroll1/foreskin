//! What a plan holds. Later tasks add blocks, belts and inserters to [`PlanSurface`].

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::block::{Block, PlanLink};
use super::footprint::Footprint;
use crate::geometry::{Direction, TilePosition};
use crate::sprites::Facing;

/// Unique within a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlanId(pub u32);

/// The four ways a planned entity can face.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlanDirection {
    #[default]
    North,
    East,
    South,
    West,
}

impl PlanDirection {
    /// A quarter turn clockwise.
    pub fn turned(self) -> Self {
        match self {
            Self::North => Self::East,
            Self::East => Self::South,
            Self::South => Self::West,
            Self::West => Self::North,
        }
    }

    /// East and west swap width and height.
    pub fn is_sideways(self) -> bool {
        matches!(self, Self::East | Self::West)
    }

    pub fn direction(self) -> Direction {
        match self {
            Self::North => Direction::NORTH,
            Self::East => Direction::EAST,
            Self::South => Direction::SOUTH,
            Self::West => Direction::WEST,
        }
    }

    pub fn facing(self) -> Facing {
        Facing::of(self.direction())
    }
}

/// The save a plan was made on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveRef {
    /// The file name.
    pub name: String,
    /// Where it was when loaded.
    pub path: PathBuf,
}

impl SaveRef {
    pub fn of(path: &Path) -> Self {
        let name = path.file_name().unwrap_or(path.as_os_str());
        Self {
            name: name.to_string_lossy().into_owned(),
            path: path.to_path_buf(),
        }
    }
}

fn one_tile() -> (u32, u32) {
    (1, 1)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedEntity {
    pub id: PlanId,
    /// The entity prototype.
    pub name: String,
    /// The tile of the footprint's top left.
    pub position: TilePosition,
    #[serde(default)]
    pub direction: PlanDirection,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipe: Option<String>,
    /// Width and height facing north, kept so a plan can be drawn without its save's map or
    /// with a prototype the map does not know.
    #[serde(default = "one_tile")]
    pub size: (u32, u32),
}

impl PlannedEntity {
    pub fn footprint(&self) -> Footprint {
        Footprint::new(self.position, self.size, self.direction)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanSurface {
    #[serde(default)]
    pub entities: Vec<PlannedEntity>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocks: Vec<Block>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<PlanLink>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    /// `None` until something is planned on a loaded map.
    #[serde(default)]
    pub save_ref: Option<SaveRef>,
    /// By surface name, which is stable across saves.
    #[serde(default)]
    pub surfaces: BTreeMap<String, PlanSurface>,
}

impl Plan {
    /// Whether nothing is planned; the save does not count.
    pub fn is_empty(&self) -> bool {
        self.surfaces.values().all(|surface| surface.entities.is_empty())
    }

    pub fn entities(&self, surface: &str) -> &[PlannedEntity] {
        self.surfaces.get(surface).map_or(&[], |found| &found.entities)
    }

    pub fn entity(&self, surface: &str, id: PlanId) -> Option<&PlannedEntity> {
        self.entities(surface).iter().find(|entity| entity.id == id)
    }

    /// An id no entry of any surface has.
    pub(super) fn next_id(&self) -> u32 {
        let ids = self.surfaces.values().flat_map(|surface| &surface.entities);
        let max = ids.map(|entity| entity.id.0).max();
        max.map_or(1, |max| max.saturating_add(1))
    }

    /// Throws away everything planned.
    pub fn clear(&mut self) {
        self.surfaces.clear();
    }
}
