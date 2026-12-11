//! The ground of the visible chunks and, zoomed out, the entities on it, as one texture each a
//! chunk. Textures are made when first seen and dropped once far off screen.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use eframe::egui::{Color32, ColorImage, Context, Painter, Rect, TextureFilter, TextureHandle, TextureOptions, pos2};
use foreskin_map::geometry::{CHUNK_SIZE, ChunkPosition};
use foreskin_map::snapshot::{MapSnapshot, Surface};
use foreskin_map::view::{WorldRect, chunk_rect, entity_pixels, tile_pixels, visible_chunks};

use super::camera::{Camera, DETAIL_SCALE};

/// Textures made in one frame at most, so that a first look does not stall.
const NEW_PER_FRAME: usize = 96;
/// Textures kept besides twice the visible ones.
const SPARE: usize = 256;
/// Pixels per tile the entity textures come in.
const LEVELS: [u32; 4] = [1, 2, 4, 8];

/// The pixels per tile of the entity textures at a camera scale.
fn level(scale: f64) -> u32 {
    LEVELS
        .into_iter()
        .find(|&level| f64::from(level) * 1.5 > scale)
        .unwrap_or(8)
}

fn upload(ctx: &Context, side: usize, pixels: &[[u8; 4]], options: TextureOptions) -> TextureHandle {
    let image = ColorImage::from_rgba_unmultiplied([side, side], pixels.as_flattened());
    ctx.load_texture("map-chunk", image, options)
}

#[derive(Default)]
pub struct TileLayer {
    ground: HashMap<ChunkPosition, TextureHandle>,
    /// By chunk and pixels per tile; `None` where a chunk has no entities.
    entities: HashMap<(ChunkPosition, u32), Option<TextureHandle>>,
}

impl TileLayer {
    /// Draws the chunks in view. Below [`DETAIL_SCALE`] the entities are drawn with them.
    pub fn paint(&mut self, painter: &Painter, snapshot: &MapSnapshot, surface: &Surface, camera: Camera, area: Rect) {
        let ctx = painter.ctx();
        let view = camera.visible(area);
        let overview = (camera.scale < DETAIL_SCALE).then(|| level(camera.scale));
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        // Nearest keeps tiles sharp; shrunk entity boxes are averaged so that none vanishes.
        let smooth = TextureOptions {
            minification: TextureFilter::Linear,
            ..TextureOptions::NEAREST
        };
        let mut budget = NEW_PER_FRAME;
        let mut missing = false;
        for chunk in visible_chunks(surface, view) {
            let at = chunk.position;
            let rect = camera.screen_rect(area, chunk_rect(at));
            if let Entry::Vacant(slot) = self.ground.entry(at) {
                if budget > 0 {
                    budget -= 1;
                    let pixels = tile_pixels(snapshot, chunk);
                    slot.insert(upload(ctx, CHUNK_SIZE as usize, &pixels, TextureOptions::NEAREST));
                } else {
                    missing = true;
                }
            }
            if let Some(texture) = self.ground.get(&at) {
                painter.image(texture.id(), rect, uv, Color32::WHITE);
            }
            let Some(wanted) = overview else {
                continue;
            };
            if let Entry::Vacant(slot) = self.entities.entry((at, wanted)) {
                if budget > 0 {
                    budget -= 1;
                    let texture = entity_pixels(snapshot, surface, at, wanted)
                        .map(|pixels| upload(ctx, (CHUNK_SIZE as u32 * wanted) as usize, &pixels, smooth));
                    slot.insert(texture);
                } else {
                    missing = true;
                }
            }
            // Until the wanted one is made, one of another zoom stands in.
            let found = std::iter::once(wanted)
                .chain(LEVELS)
                .find_map(|level| self.entities.get(&(at, level)));
            if let Some(Some(texture)) = found {
                painter.image(texture.id(), rect, uv, Color32::WHITE);
            }
        }
        if missing {
            ctx.request_repaint();
        }
        self.evict(surface, view, overview);
    }

    fn evict(&mut self, surface: &Surface, view: WorldRect, overview: Option<u32>) {
        if self.ground.len().max(self.entities.len()) <= SPARE {
            return;
        }
        let limit = visible_chunks(surface, view).count() * 2 + SPARE;
        if self.ground.len().max(self.entities.len()) <= limit {
            return;
        }
        // A screen around the view is kept for panning back.
        let keep = view.expanded((view.max.x - view.min.x).max(view.max.y - view.min.y) / 2.0);
        self.ground.retain(|&at, _| chunk_rect(at).intersects(keep));
        self.entities.retain(|&(at, level), _| {
            let current = overview.is_none_or(|wanted| wanted == level);
            current && chunk_rect(at).intersects(keep)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entity_textures_follow_the_zoom() {
        assert_eq!([0.05, 1.0, 2.0, 4.0, 7.9].map(level), [1, 1, 2, 4, 8]);
    }
}
