//! Chunks as pictures in map colors, RGBA, row-major.

use super::{DrawLayer, chunk_rect, draw_layer, entity_box};
use crate::geometry::{CHUNK_SIZE, ChunkPosition};
use crate::snapshot::{Chunk, Color, EntityId, EntityPrototype, MapSnapshot, Surface, TilePrototype};

/// A tile without a map color.
const NO_TILE_COLOR: [u8; 4] = [48, 48, 48, 255];
/// An entity without a map color.
const NO_ENTITY_COLOR: [u8; 4] = [96, 128, 160, 255];

fn opaque(color: Color) -> [u8; 4] {
    [color.r, color.g, color.b, 255]
}

pub fn tile_color(tile: Option<&TilePrototype>) -> [u8; 4] {
    tile.and_then(|tile| tile.map_color).map_or(NO_TILE_COLOR, opaque)
}

pub fn entity_color(prototype: Option<&EntityPrototype>) -> [u8; 4] {
    prototype
        .and_then(|prototype| prototype.map_color)
        .map_or(NO_ENTITY_COLOR, opaque)
}

/// 32x32 pixels, one a tile.
pub fn tile_pixels(snapshot: &MapSnapshot, chunk: &Chunk) -> Vec<[u8; 4]> {
    let side = CHUNK_SIZE as usize;
    let mut pixels = Vec::with_capacity(side * side);
    for run in &chunk.tiles {
        let color = tile_color(snapshot.tile(run.tile));
        pixels.extend(std::iter::repeat_n(color, usize::from(run.count)));
    }
    pixels.resize(side * side, [0, 0, 0, 255]);
    pixels
}

/// The entities over a chunk as boxes, `per_tile` pixels a tile, transparent elsewhere. `None`
/// where there is none. Entities of the neighbouring chunks reaching in are drawn too.
pub fn entity_pixels(
    snapshot: &MapSnapshot,
    surface: &Surface,
    position: ChunkPosition,
    per_tile: u32,
) -> Option<Vec<[u8; 4]>> {
    let side = CHUNK_SIZE as usize * per_tile as usize;
    let area = chunk_rect(position);
    let first = ChunkPosition::new(position.x - 1, position.y - 1);
    let last = ChunkPosition::new(position.x + 1, position.y + 1);
    let scale = f64::from(per_tile);
    let mut pixels: Option<Vec<[u8; 4]>> = None;
    // Resources first, so that what stands on them stays visible.
    for resources in [true, false] {
        for chunk in surface.chunks_between(first, last) {
            for index in chunk.entities.clone() {
                let Some(entity) = surface.entity(EntityId(index)) else {
                    continue;
                };
                let prototype = snapshot.prototype(entity.prototype);
                let resource = prototype.is_some_and(|p| draw_layer(&p.kind) == DrawLayer::Resource);
                if resource != resources {
                    continue;
                }
                let found = entity_box(snapshot, entity);
                if !found.intersects(area) {
                    continue;
                }
                // At least a pixel, even where both edges round to the same one.
                let span = |low: f64, high: f64| {
                    let from = (low * scale).round() as i64;
                    let to = ((high * scale).round() as i64).max(from + 1);
                    let inside = |at: i64| at.clamp(0, side as i64) as usize;
                    inside(from)..inside(to)
                };
                let columns = span(found.min.x - area.min.x, found.max.x - area.min.x);
                let rows = span(found.min.y - area.min.y, found.max.y - area.min.y);
                if columns.is_empty() || rows.is_empty() {
                    continue;
                }
                let color = entity_color(prototype);
                let pixels = pixels.get_or_insert_with(|| vec![[0; 4]; side * side]);
                for row in rows {
                    pixels[row * side + columns.start..row * side + columns.end].fill(color);
                }
            }
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::super::testing::{entity, snapshot};
    use super::*;

    #[test]
    fn draws_boxes_across_chunk_borders() {
        let snapshot = snapshot(vec![entity("ore", 32.5, 0.5), entity("assembler", 32.5, 1.5)]);
        let surface = &snapshot.surfaces[0];
        let east = entity_pixels(&snapshot, surface, ChunkPosition::new(1, 0), 1).unwrap();
        let assembler = entity_color(snapshot.prototype(surface.entities[1].prototype));
        // The assembler covers its tiles, over the ore.
        assert_eq!(east[32], assembler);
        assert_eq!(east[0], assembler);
        // It reaches into the chunk west of it.
        let west = entity_pixels(&snapshot, surface, ChunkPosition::new(0, 0), 2).unwrap();
        assert_eq!(west[2 * 64 + 63], assembler);
        assert_eq!(west[2 * 64 + 60], [0; 4]);
        assert_eq!(entity_pixels(&snapshot, surface, ChunkPosition::new(5, 5), 1), None);

        let tiles = tile_pixels(&snapshot, &surface.chunks[0]);
        assert_eq!(tiles.len(), 1024);
        assert_eq!(tiles[0], [10, 20, 30, 255]);
    }
}
