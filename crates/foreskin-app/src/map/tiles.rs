//! The ground of the visible chunks and, zoomed out, the entities on it, as one texture each a
//! chunk. Textures are made when first seen and dropped once far off screen.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::time::{Duration, Instant};

use eframe::egui::{Color32, ColorImage, Context, Painter, Rect, TextureFilter, TextureHandle, TextureOptions, pos2};
use foreskin_map::geometry::{CHUNK_SIZE, ChunkPosition};
use foreskin_map::snapshot::{MapSnapshot, Surface};
use foreskin_map::view::{WorldRect, chunk_rect, entity_pixels, tile_pixels, visible_chunks};

use super::camera::{Camera, DETAIL_SCALE};

/// Textures made in one frame at most, so that a first look does not stall.
const NEW_PER_FRAME: usize = 96;
/// Time after which no more new textures are made in a frame.
const NEW_TEXTURE_TIME: Duration = Duration::from_millis(4);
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

/// How many new textures a frame may still make: [`NEW_PER_FRAME`], and while `has_time`.
struct Budget<'a> {
    made: usize,
    has_time: &'a mut dyn FnMut() -> bool,
}

impl<'a> Budget<'a> {
    fn new(has_time: &'a mut dyn FnMut() -> bool) -> Self {
        Self { made: 0, has_time }
    }

    /// Whether to make one more texture. The first is always made, so a frame makes progress.
    fn take(&mut self) -> bool {
        let allowed = self.made == 0 || (self.made < NEW_PER_FRAME && (self.has_time)());
        self.made += usize::from(allowed);
        allowed
    }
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
        let mut started = None;
        let mut has_time = || started.get_or_insert_with(Instant::now).elapsed() < NEW_TEXTURE_TIME;
        let mut budget = Budget::new(&mut has_time);
        let mut missing = false;
        for chunk in visible_chunks(surface, view) {
            let at = chunk.position;
            let rect = camera.screen_rect(area, chunk_rect(at));
            if let Entry::Vacant(slot) = self.ground.entry(at) {
                if budget.take() {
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
                if budget.take() {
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
    fn new_textures_stop_with_the_time_but_one_is_always_made() {
        let mut calls = 0;
        let mut out_of_time = || {
            calls += 1;
            false
        };
        let mut budget = Budget::new(&mut out_of_time);
        assert!(budget.take());
        assert!(!budget.take());
        assert!(!budget.take());
        assert_eq!(calls, 2);

        let mut left = 2;
        let mut some_time = || {
            left -= 1;
            left >= 0
        };
        let mut budget = Budget::new(&mut some_time);
        let mut made = 0;
        for _ in 0..6 {
            made += usize::from(budget.take());
        }
        assert_eq!(made, 3);
    }

    #[test]
    fn new_textures_have_a_cap() {
        let mut always = || true;
        let mut budget = Budget::new(&mut always);
        let mut made = 0;
        for _ in 0..NEW_PER_FRAME + 10 {
            made += usize::from(budget.take());
        }
        assert_eq!(made, NEW_PER_FRAME);
    }

    #[test]
    fn entity_textures_follow_the_zoom() {
        assert_eq!([0.05, 1.0, 2.0, 4.0, 7.9].map(level), [1, 1, 2, 4, 8]);
    }
}
