//! Positions, rectangles and directions on a surface. `x` grows east, `y` grows south.

use serde::{Deserialize, Serialize};

/// Tiles along each side of a chunk.
pub const CHUNK_SIZE: i32 = 32;

/// A point in tile units.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Position {
    pub x: f64,
    pub y: f64,
}

impl Position {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// The tile holding this point.
    pub fn tile(self) -> TilePosition {
        TilePosition::new(self.x.floor() as i32, self.y.floor() as i32)
    }
}

/// A tile, by its north west corner.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TilePosition {
    pub x: i32,
    pub y: i32,
}

impl TilePosition {
    pub fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub fn chunk(self) -> ChunkPosition {
        ChunkPosition::new(self.x.div_euclid(CHUNK_SIZE), self.y.div_euclid(CHUNK_SIZE))
    }

    /// Row-major index of this tile within its chunk.
    pub fn index_in_chunk(self) -> usize {
        (self.y.rem_euclid(CHUNK_SIZE) * CHUNK_SIZE + self.x.rem_euclid(CHUNK_SIZE)) as usize
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChunkPosition {
    pub x: i32,
    pub y: i32,
}

impl ChunkPosition {
    pub fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// Sort key: north to south, then west to east.
    pub fn key(self) -> (i32, i32) {
        (self.y, self.x)
    }
}

/// Tiles from `min` up to, but not including, `max`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileRect {
    pub min: TilePosition,
    pub max: TilePosition,
}

impl TileRect {
    pub fn new(min: TilePosition, max: TilePosition) -> Self {
        Self { min, max }
    }

    pub fn is_empty(self) -> bool {
        self.max.x <= self.min.x || self.max.y <= self.min.y
    }
}

/// A box relative to an entity's position.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct BoundingBox {
    pub left_top: Position,
    pub right_bottom: Position,
}

/// `defines.direction` of Factorio 2.0: sixteen steps clockwise from north.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Direction(pub u8);

impl Direction {
    pub const NORTH: Self = Self(0);
    pub const EAST: Self = Self(4);
    pub const SOUTH: Self = Self(8);
    pub const WEST: Self = Self(12);

    /// East and west swap an entity's width and height.
    pub fn is_sideways(self) -> bool {
        self == Self::EAST || self == Self::WEST
    }
}
