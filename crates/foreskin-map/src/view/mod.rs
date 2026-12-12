//! What a map view needs from a snapshot, without any UI: which chunks are on screen, in what
//! order entities are drawn, what is under a point, how surfaces are listed, the pixels of a
//! chunk and the text about an entity.

mod describe;
mod hit;
mod order;
mod raster;
mod shape;
mod surfaces;
mod visible;

#[cfg(test)]
mod testing;

pub use describe::{NameKind, describe, direction_name, group_digits};
pub use hit::entity_at;
pub use order::{DrawLayer, draw_layer, sort_for_drawing};
pub use raster::{entity_color, entity_pixels, tile_color, tile_pixels};
pub use shape::{entity_box, map_box, turned_box};
pub use surfaces::{SurfaceEntry, surface_order};
pub use visible::{ChunkRange, WorldRect, chunk_rect, regrown_range, start_position, surface_bounds, visible_chunks};
