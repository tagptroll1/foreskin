//! A small map for the tests of the plan.

use std::collections::BTreeMap;

use super::commands::NewEntity;
use super::model::PlanDirection;
use crate::geometry::{BoundingBox, CHUNK_SIZE, ChunkPosition, Direction, Position, TilePosition};
use crate::snapshot::{
    Chunk, Entity, EntityDetails, EntityPrototype, MapSnapshot, PrototypeId, Surface, TileId, TilePrototype, TileRun,
};

pub(super) fn at(x: i32, y: i32) -> TilePosition {
    TilePosition::new(x, y)
}

/// Name, type, size and how far the collision box reaches from the middle, across and down.
type Proto = (&'static str, &'static str, (u32, u32), (f64, f64));

const PROTOTYPES: [Proto; 7] = [
    ("assembler", "assembling-machine", (3, 3), (1.2, 1.2)),
    ("belt", "transport-belt", (1, 1), (0.4, 0.4)),
    ("cliff", "cliff", (2, 2), (0.9, 0.9)),
    ("offshore-pump", "offshore-pump", (1, 1), (0.4, 0.4)),
    ("ore", "resource", (1, 1), (0.1, 0.1)),
    ("splitter", "splitter", (2, 1), (0.9, 0.4)),
    ("stone-furnace", "furnace", (2, 2), (0.7, 0.7)),
];

pub(super) fn new_entity(name: &str, position: TilePosition) -> NewEntity {
    let size = PROTOTYPES.iter().find(|p| p.0 == name).map_or((1, 1), |p| p.2);
    NewEntity {
        name: name.into(),
        size,
        position,
        direction: PlanDirection::North,
        recipe: None,
        settings: None,
    }
}

/// The surface "nauvis" with the chunks at 0,-1 and 0,0 charted: grass, but for row 8, which
/// is water, and row 9, which is `se-space`. A stone furnace covers 10..12 by -4..-2, a cliff
/// 20..22 by 0..2 and there is ore on 5,5.
pub(super) fn map() -> MapSnapshot {
    let prototypes = PROTOTYPES
        .iter()
        .map(|&(name, kind, (tile_width, tile_height), (x, y))| EntityPrototype {
            name: name.into(),
            kind: kind.into(),
            tile_width,
            tile_height,
            collision_box: BoundingBox {
                left_top: Position::new(-x, -y),
                right_bottom: Position::new(x, y),
            },
            map_color: None,
            belt_speed: None,
            inserter: None,
            max_underground_distance: None,
            beacon: None,
            pole: None,
            electric: false,
        })
        .collect();
    let tiles = ["grass", "water", "se-space"]
        .iter()
        .map(|&name| TilePrototype {
            name: name.into(),
            map_color: None,
        })
        .collect();
    let entity = |name: &str, x: f64, y: f64| Entity {
        prototype: PrototypeId(PROTOTYPES.iter().position(|p| p.0 == name).unwrap_or(0) as u32),
        position: Position::new(x, y),
        direction: Direction::NORTH,
        details: EntityDetails::Plain,
    };
    let run = |tile: u16, rows: i32| TileRun {
        tile: TileId(tile),
        count: (rows * CHUNK_SIZE) as u16,
    };
    let north = Chunk {
        position: ChunkPosition::new(0, -1),
        tiles: vec![run(0, CHUNK_SIZE)],
        entities: 0..1,
    };
    let south = Chunk {
        position: ChunkPosition::new(0, 0),
        tiles: vec![run(0, 8), run(1, 1), run(2, 1), run(0, CHUNK_SIZE - 10)],
        entities: 1..3,
    };
    let surface = Surface {
        game_index: 1,
        name: "nauvis".into(),
        label: "Nauvis".into(),
        zone: None,
        chunks: vec![north, south],
        entities: vec![
            entity("stone-furnace", 11.0, -3.0),
            entity("cliff", 21.0, 1.0),
            entity("ore", 5.5, 5.5),
        ],
    };
    MapSnapshot::new(BTreeMap::new(), vec![surface], prototypes, tiles)
}
