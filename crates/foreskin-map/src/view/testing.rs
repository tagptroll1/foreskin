//! Small snapshots for the tests of this module.

use std::collections::BTreeMap;

use crate::geometry::{BoundingBox, CHUNK_SIZE, ChunkPosition, Direction, Position};
use crate::snapshot::{
    Chunk, Color, Entity, EntityDetails, EntityPrototype, MapSnapshot, PrototypeId, Surface, TileId, TilePrototype,
    TileRun,
};

pub(super) fn prototype(name: &str, kind: &str, left_top: (f64, f64), right_bottom: (f64, f64)) -> EntityPrototype {
    EntityPrototype {
        name: name.into(),
        kind: kind.into(),
        tile_width: 1,
        tile_height: 1,
        collision_box: BoundingBox {
            left_top: Position::new(left_top.0, left_top.1),
            right_bottom: Position::new(right_bottom.0, right_bottom.1),
        },
        map_color: None,
        belt_speed: None,
        inserter: None,
        max_underground_distance: None,
        beacon: None,
        pole: None,
        electric: false,
    }
}

/// Sorted by name, as a snapshot needs them.
fn prototypes() -> Vec<EntityPrototype> {
    let color = |r, g, b| Some(Color { r, g, b, a: 255 });
    let mut assembler = prototype("assembler", "assembling-machine", (-1.2, -1.2), (1.2, 1.2));
    assembler.map_color = color(0, 93, 148);
    let mut belt = prototype("belt", "transport-belt", (-0.4, -0.4), (0.4, 0.4));
    belt.belt_speed = Some(0.031_25);
    let mut ore = prototype("ore", "resource", (-0.1, -0.1), (0.1, 0.1));
    ore.map_color = color(106, 134, 148);
    vec![
        assembler,
        belt,
        prototype("inserter", "inserter", (-0.15, -0.15), (0.15, 0.15)),
        ore,
        prototype("splitter", "splitter", (-0.9, -0.4), (0.9, 0.4)),
    ]
}

fn chunk(position: ChunkPosition, entities: std::ops::Range<u32>) -> Chunk {
    Chunk {
        position,
        tiles: vec![TileRun {
            tile: TileId(0),
            count: (CHUNK_SIZE * CHUNK_SIZE) as u16,
        }],
        entities,
    }
}

fn surface(chunks: Vec<Chunk>, entities: Vec<Entity>) -> Surface {
    Surface {
        game_index: 1,
        name: "nauvis".into(),
        label: "nauvis".into(),
        zone: None,
        chunks,
        entities,
    }
}

/// Chunks given by x and y.
pub(super) fn surface_with_chunks(positions: &[(i32, i32)]) -> Surface {
    let mut positions: Vec<ChunkPosition> = positions.iter().map(|&(x, y)| ChunkPosition::new(x, y)).collect();
    positions.sort_by_key(|position| position.key());
    surface(
        positions.into_iter().map(|position| chunk(position, 0..0)).collect(),
        Vec::new(),
    )
}

pub(super) fn with_surfaces(surfaces: Vec<Surface>) -> MapSnapshot {
    let tile = TilePrototype {
        name: "grass".into(),
        map_color: Some(Color {
            r: 10,
            g: 20,
            b: 30,
            a: 255,
        }),
    };
    MapSnapshot::new(BTreeMap::new(), surfaces, prototypes(), vec![tile])
}

/// Prototype name, position, details.
pub(super) struct Placed(pub &'static str, pub Position, pub EntityDetails);

pub(super) fn entity(name: &'static str, x: f64, y: f64) -> Placed {
    Placed(name, Position::new(x, y), EntityDetails::Plain)
}

/// One surface holding the entities. Their ids follow the chunks, then the order given.
pub(super) fn snapshot(mut placed: Vec<Placed>) -> MapSnapshot {
    placed.sort_by_key(|p| p.1.tile().chunk().key());
    let prototypes = prototypes();
    let mut chunks: Vec<Chunk> = Vec::new();
    let mut entities = Vec::new();
    for Placed(name, position, details) in placed {
        let index = entities.len() as u32;
        let at = position.tile().chunk();
        match chunks.last_mut().filter(|chunk| chunk.position == at) {
            Some(chunk) => chunk.entities.end = index + 1,
            None => chunks.push(chunk(at, index..index + 1)),
        }
        let prototype = prototypes.iter().position(|p| p.name == name).unwrap();
        entities.push(Entity {
            prototype: PrototypeId(prototype as u32),
            position,
            direction: Direction::NORTH,
            details,
        });
    }
    with_surfaces(vec![surface(chunks, entities)])
}
