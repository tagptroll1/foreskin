//! Turns an export folder into a [`MapSnapshot`].

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::Path;

use super::{MAP_MOD, MapReadError, raw};
use crate::geometry::{CHUNK_SIZE, ChunkPosition, Direction};
use crate::snapshot::{
    BeaconPrototype, Chunk, Color, Entity, EntityDetails, EntityPrototype, InserterPrototype, MapSnapshot,
    PolePrototype, PrototypeId, Surface, TileId, TilePrototype, TileRun, Zone,
};

const CHUNK_TILES: u32 = (CHUNK_SIZE * CHUNK_SIZE) as u32;

/// Parses `index.json` and the surface files of an export folder.
pub fn parse_export(folder: &Path) -> Result<MapSnapshot, MapReadError> {
    let text = fs::read_to_string(folder.join("index.json"))
        .map_err(|error| MapReadError::failed(format!("the map export did not complete: {error}")))?;
    let mut index: raw::Index = serde_json::from_str(&text).map_err(MapReadError::failed)?;
    // The reader's own mod is not part of the save.
    index.mods.remove(MAP_MOD.name);

    let prototypes: Vec<EntityPrototype> = index
        .entities
        .into_iter()
        .map(|(name, raw)| entity_prototype(name, raw))
        .collect();

    let mut colors: BTreeMap<String, Option<Color>> = index
        .tiles
        .into_iter()
        .map(|(name, tile)| (name, tile.map_color.map(color)))
        .collect();
    for name in index.surfaces.iter().flat_map(|surface| &surface.tiles) {
        colors.entry(name.clone()).or_default();
    }
    if colors.len() > usize::from(u16::MAX) {
        return Err(MapReadError::failed("too many kinds of tiles"));
    }
    let tiles: Vec<TilePrototype> = colors
        .into_iter()
        .map(|(name, map_color)| TilePrototype { name, map_color })
        .collect();

    index.surfaces.sort_by(|a, b| a.index.total_cmp(&b.index));
    let mut surfaces = Vec::with_capacity(index.surfaces.len());
    for surface in index.surfaces {
        surfaces.push(parse_surface(folder, surface, &prototypes, &tiles)?);
    }
    Ok(MapSnapshot::new(index.mods, surfaces, prototypes, tiles))
}

fn parse_surface(
    folder: &Path,
    raw: raw::Surface,
    prototypes: &[EntityPrototype],
    tiles: &[TilePrototype],
) -> Result<Surface, MapReadError> {
    let game_index = raw.index as u32;
    // Surface palette index -> snapshot tile id. Every palette name is in `tiles`.
    let palette: Vec<TileId> = raw
        .tiles
        .iter()
        .filter_map(|name| tiles.binary_search_by(|tile| tile.name.cmp(name)).ok())
        .map(|at| TileId(at as u16))
        .collect();

    let path = folder.join(format!("surface-{game_index}.jsonl"));
    let file = File::open(path).map_err(MapReadError::failed)?;
    let mut chunks: Vec<(ChunkPosition, Vec<TileRun>, Vec<Entity>)> = Vec::new();
    for line in BufReader::new(file).lines() {
        let line = line.map_err(MapReadError::failed)?;
        if line.trim().is_empty() {
            continue;
        }
        let chunk: raw::Chunk = serde_json::from_str(&line).map_err(MapReadError::failed)?;
        let position = ChunkPosition::new(chunk.x as i32, chunk.y as i32);
        let runs = tile_runs(&chunk.tiles, &palette)?;
        let mut entities = Vec::new();
        for entity in chunk.entities {
            // An entity on a border belongs to the one chunk holding its position.
            if entity.position.tile().chunk() == position {
                entities.push(parse_entity(entity, prototypes)?);
            }
        }
        chunks.push((position, runs, entities));
    }
    chunks.sort_by_key(|(position, _, _)| position.key());

    let mut entities = Vec::new();
    let chunks = chunks
        .into_iter()
        .map(|(position, tiles, own)| {
            let start = entities.len() as u32;
            entities.extend(own);
            Chunk {
                position,
                tiles,
                entities: start..entities.len() as u32,
            }
        })
        .collect();

    let zone = raw.zone.map(|zone| Zone {
        name: zone.name,
        kind: zone.kind,
        index: zone.index as u32,
        parent_index: zone.parent_index.map(|index| index as u32),
        parent_name: zone.parent_name,
    });
    let label = zone
        .as_ref()
        .map(|zone| zone.name.clone())
        .or(raw.platform_name)
        .unwrap_or_else(|| raw.name.clone());
    Ok(Surface {
        game_index,
        name: raw.name,
        label,
        zone,
        chunks,
        entities,
    })
}

fn tile_runs(raw: &[(f64, f64)], palette: &[TileId]) -> Result<Vec<TileRun>, MapReadError> {
    let mut total = 0;
    let mut runs = Vec::with_capacity(raw.len());
    for &(index, count) in raw {
        let tile = palette
            .get(index as usize)
            .copied()
            .ok_or_else(|| MapReadError::failed("a tile is missing from the palette"))?;
        let count = count as u32;
        if count > CHUNK_TILES - total {
            return Err(MapReadError::failed("a chunk has too many tiles"));
        }
        total += count;
        runs.push(TileRun {
            tile,
            count: count as u16,
        });
    }
    if total != CHUNK_TILES {
        return Err(MapReadError::failed("a chunk has too few tiles"));
    }
    Ok(runs)
}

fn parse_entity(raw: raw::Entity, prototypes: &[EntityPrototype]) -> Result<Entity, MapReadError> {
    let prototype = prototypes
        .binary_search_by(|p| p.name.cmp(&raw.name))
        .map_err(|_| MapReadError::failed(format!("no prototype for entity \"{}\"", raw.name)))?;
    let details = if let Some(kind) = raw.belt_to_ground_type {
        EntityDetails::UndergroundBelt { kind }
    } else if let (Some(pickup), Some(drop)) = (raw.pickup_position, raw.drop_position) {
        EntityDetails::Inserter {
            pickup,
            drop,
            stack_size_override: raw.inserter_stack_size_override.unwrap_or_default() as u32,
        }
    } else if raw.splitter_input_priority.is_some() || raw.splitter_output_priority.is_some() {
        EntityDetails::Splitter {
            input_priority: raw.splitter_input_priority.unwrap_or_default(),
            output_priority: raw.splitter_output_priority.unwrap_or_default(),
            filter: raw.splitter_filter,
        }
    } else if let Some(amount) = raw.amount {
        EntityDetails::Resource { amount: amount as u64 }
    } else if let Some(recipe) = raw.recipe {
        EntityDetails::Crafter { recipe }
    } else {
        EntityDetails::Plain
    };
    Ok(Entity {
        prototype: PrototypeId(prototype as u32),
        position: raw.position,
        direction: Direction(raw.direction as u8),
        details,
    })
}

fn entity_prototype(name: String, raw: raw::EntityPrototype) -> EntityPrototype {
    let inserter = match (raw.inserter_pickup_position, raw.inserter_drop_position) {
        (Some(pickup_offset), Some(drop_offset)) => Some(InserterPrototype {
            rotation_speed: raw.rotation_speed.unwrap_or_default(),
            extension_speed: raw.extension_speed.unwrap_or_default(),
            bulk: raw.bulk,
            pickup_offset,
            drop_offset,
        }),
        _ => None,
    };
    let beacon = match (raw.supply_area_distance, raw.kind == "beacon") {
        (Some(supply_area_distance), true) => Some(BeaconPrototype {
            supply_area_distance,
            module_slots: raw.module_slots.unwrap_or_default() as u32,
            distribution_effectivity: raw.distribution_effectivity.unwrap_or_default(),
        }),
        _ => None,
    };
    let pole = match (
        raw.supply_area_distance,
        raw.max_wire_distance,
        raw.kind == "electric-pole",
    ) {
        (Some(supply_area_distance), Some(max_wire_distance), true) => Some(PolePrototype {
            supply_area_distance,
            max_wire_distance,
        }),
        _ => None,
    };
    EntityPrototype {
        name,
        kind: raw.kind,
        tile_width: raw.tile_width as u32,
        tile_height: raw.tile_height as u32,
        collision_box: raw.collision_box,
        map_color: raw.map_color.map(color),
        belt_speed: raw.belt_speed,
        inserter,
        max_underground_distance: raw.max_underground_distance.map(|distance| distance as u32),
        beacon,
        pole,
        electric: raw.electric,
    }
}

fn color(raw: raw::Color) -> Color {
    let largest = raw.r.max(raw.g).max(raw.b);
    let scale = if largest <= 1.0 { 255.0 } else { 1.0 };
    let byte = |value: f64| (value * scale).round().clamp(0.0, 255.0) as u8;
    Color {
        r: byte(raw.r),
        g: byte(raw.g),
        b: byte(raw.b),
        a: raw.a.map_or(255, byte),
    }
}
