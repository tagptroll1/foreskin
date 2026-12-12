//! Entities drawn one by one, zoomed in: their sprites, or a box and icon where there is none.

use std::collections::HashMap;

use eframe::egui::emath::Rot2;
use eframe::egui::{
    Color32, ColorImage, Context, Mesh, Painter, Rect, Shape, Stroke, StrokeKind, TextureHandle, TextureId,
    TextureOptions, pos2, vec2,
};
use foreskin_data::icons::{IconEntry, decode_png};
use foreskin_data::model::DataCache;
use foreskin_map::geometry::Position;
use foreskin_map::snapshot::{Entity, EntityDetails, EntityId, EntityPrototype, SurfaceId};
use foreskin_map::sprites::{Facing, SpriteImage, Variant, variants_of};
use foreskin_map::view::{ChunkRange, entity_box, entity_color, regrown_range, sort_for_drawing};

use super::camera::{Camera, DETAIL_SCALE};
use super::job::LoadedMap;

/// How far a sprite may reach from its entity's position, in tiles.
const SPRITE_REACH: f64 = 24.0;
/// Chunks kept sorted beyond the needed ones, so that small pans do not sort again.
const ORDER_MARGIN: i32 = 2;
/// Sprite images decoded in one frame at most; the rest wait for the next.
const SPRITE_UPLOADS_PER_FRAME: usize = 32;
/// The share of an inserter's reach covered by the lower half of its arm.
const HAND_BASE_SHARE: f64 = 0.55;

pub(super) fn full_uv() -> Rect {
    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))
}

fn upload_sprite(ctx: &Context, sprite: &SpriteImage) -> Option<TextureHandle> {
    match decode_png(&sprite.png) {
        Ok(decoded) => {
            let size = [decoded.width() as usize, decoded.height() as usize];
            let image = ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
            Some(ctx.load_texture("map-sprite", image, TextureOptions::LINEAR))
        }
        Err(error) => {
            log::error!("Failed to decode a sprite: {error}");
            None
        }
    }
}

/// Textures of the sprites, decoded when first drawn. Keyed by the image, which variants share.
#[derive(Default)]
pub struct SpriteTextures {
    textures: HashMap<usize, Option<TextureHandle>>,
    /// Decodes done since the frame began.
    decoded: usize,
}

impl SpriteTextures {
    /// Starts a frame's decode budget. Called once a frame, not by `get`.
    pub(super) fn begin_frame(&mut self) {
        self.decoded = 0;
    }

    /// `None` for an image that failed to decode, or that waits for the budget of a later frame.
    pub(super) fn get(&mut self, ctx: &Context, image: &SpriteImage) -> Option<TextureId> {
        let key = std::ptr::from_ref(image) as usize;
        if !self.textures.contains_key(&key) {
            if self.decoded >= SPRITE_UPLOADS_PER_FRAME {
                ctx.request_repaint();
                return None;
            }
            self.decoded += 1;
            self.textures.insert(key, upload_sprite(ctx, image));
        }
        self.textures.get(&key)?.as_ref().map(TextureHandle::id)
    }
}

/// Icons of the entities without a sprite, from the current preset's icon cache.
#[derive(Default)]
pub struct EntityIcons {
    preset: Option<String>,
    /// By entity name.
    textures: HashMap<String, Option<TextureHandle>>,
}

/// The name of an entity's icon in a preset: the entity's, else the item's of the same name.
fn icon_name(icons: &HashMap<String, IconEntry>, entity: &str) -> Option<String> {
    ["icon.e.", "icon.i."]
        .into_iter()
        .map(|prefix| format!("{prefix}{entity}"))
        .find(|name| icons.get(name).is_some_and(|icon| !icon.png.is_empty()))
}

impl EntityIcons {
    pub(super) fn get(&mut self, ctx: &Context, data: &DataCache, entity: &str) -> Option<TextureId> {
        if self.preset != data.preset_name {
            self.preset.clone_from(&data.preset_name);
            self.textures.clear();
        }
        if !self.textures.contains_key(entity) {
            let texture = icon_name(&data.icons, entity).and_then(|name| {
                let image = crate::icons::decode(&data.icons, &name)?;
                Some(ctx.load_texture(name, image, TextureOptions::LINEAR))
            });
            self.textures.insert(entity.to_string(), texture);
        }
        self.textures.get(entity)?.as_ref().map(TextureHandle::id)
    }
}

#[derive(Default)]
pub struct EntityLayer {
    sprites: SpriteTextures,
    icons: EntityIcons,
    /// The pictures of the entities drawn so far; finding the neighbours takes a while.
    variants: HashMap<EntityId, Vec<Variant>>,
    /// The chunks `order` holds the entities of.
    chunks: Option<ChunkRange>,
    /// In drawing order.
    order: Vec<EntityId>,
}

/// Where the map is drawn, and how.
#[derive(Clone, Copy)]
pub struct Frame<'a> {
    pub painter: &'a Painter,
    pub camera: Camera,
    pub area: Rect,
    /// The preset's data, for icons.
    pub data: Option<&'a DataCache>,
}

impl Frame<'_> {
    /// Whether the zoom is close enough for sprites.
    pub fn sprites_shown(self) -> bool {
        self.camera.scale >= DETAIL_SCALE
    }
}

impl EntityLayer {
    /// The sprites uploaded for the shown map, for what else draws them.
    pub(super) fn textures_mut(&mut self) -> &mut SpriteTextures {
        &mut self.sprites
    }

    /// Forgets what belongs to one surface.
    pub fn change_surface(&mut self) {
        self.variants.clear();
        self.chunks = None;
        self.order.clear();
    }

    pub fn paint(&mut self, frame: Frame<'_>, map: &LoadedMap, surface_id: SurfaceId) {
        let Some(surface) = map.snapshot.surface(surface_id) else {
            return;
        };
        let view = frame.camera.visible(frame.area).expanded(SPRITE_REACH);
        // Entities are taken by whole chunks around the view, and sorted again only once the view
        // leaves them. Those outside the view are skipped below.
        if let Some((first, last)) = regrown_range(self.chunks, view.chunk_range(), ORDER_MARGIN) {
            self.chunks = Some((first, last));
            self.order.clear();
            let found = surface.chunks_between(first, last);
            self.order
                .extend(found.flat_map(|chunk| chunk.entities.clone()).map(EntityId));
            sort_for_drawing(&map.snapshot, surface, &mut self.order);
        }

        for &id in &self.order {
            let Some(entity) = surface.entity(id).filter(|e| view.contains(e.position)) else {
                continue;
            };
            let Some(prototype) = map.snapshot.prototype(entity.prototype) else {
                continue;
            };
            let variants = self
                .variants
                .entry(id)
                .or_insert_with(|| variants_of(&map.snapshot, surface_id, id));

            let mut drawn = false;
            for &variant in variants.iter() {
                let Some(image) = map.sprites.get(&prototype.name, variant) else {
                    continue;
                };
                let Some(texture) = self.sprites.get(frame.painter.ctx(), image) else {
                    continue;
                };
                // The caps of a belt lie on the tiles before and after it.
                let (steps, cap) = match variant {
                    Variant::BeltStart(facing) => (step(facing, -1.0), true),
                    Variant::BeltEnd(facing) => (step(facing, 1.0), true),
                    _ => ((0.0, 0.0), false),
                };
                let center = Position::new(
                    entity.position.x + steps.0 + f64::from(image.shift[0]),
                    entity.position.y + steps.1 + f64::from(image.shift[1]),
                );
                let size = vec2(image.size[0], image.size[1]) * frame.camera.scale as f32;
                let rect = Rect::from_center_size(frame.camera.to_screen(frame.area, center), size);
                frame.painter.image(texture, rect, full_uv(), Color32::WHITE);
                drawn |= !cap;
            }
            if !drawn {
                paint_box(frame, map, entity, prototype, &mut self.icons);
            }
            if let EntityDetails::Inserter { pickup, drop, .. } = entity.details {
                let (at, name) = (entity.position, &prototype.name);
                paint_hand(frame, map, &mut self.sprites, at, name, (pickup, drop), Color32::WHITE);
            }
        }
    }
}

/// One tile along `facing`, `sign` times.
fn step(facing: Facing, sign: f64) -> (f64, f64) {
    let (x, y) = facing.step();
    (f64::from(x) * sign, f64::from(y) * sign)
}

fn paint_box(frame: Frame<'_>, map: &LoadedMap, entity: &Entity, prototype: &EntityPrototype, icons: &mut EntityIcons) {
    let rect = frame.camera.screen_rect(frame.area, entity_box(&map.snapshot, entity));
    let [r, g, b, _] = entity_color(Some(prototype));
    frame.painter.rect_filled(rect, 0.0, Color32::from_rgb(r, g, b));
    frame
        .painter
        .rect_stroke(rect, 0.0, Stroke::new(1.0, Color32::BLACK), StrokeKind::Inside);
    let icon = frame
        .data
        .and_then(|data| icons.get(frame.painter.ctx(), data, &prototype.name));
    if let Some(icon) = icon {
        let side = rect.width().min(rect.height()) * 0.8;
        let at = Rect::from_center_size(rect.center(), vec2(side, side));
        frame.painter.image(icon, at, full_uv(), Color32::WHITE);
    }
}

/// How far clockwise from north an inserter's arm points, in radians.
fn hand_angle(pickup: Position, drop: Position) -> f32 {
    (drop.x - pickup.x).atan2(pickup.y - drop.y) as f32
}

/// The arm, from the inserter's middle towards its drop position.
pub(super) fn paint_hand(
    frame: Frame<'_>,
    map: &LoadedMap,
    sprites: &mut SpriteTextures,
    at: Position,
    name: &str,
    (pickup, drop): (Position, Position),
    tint: Color32,
) {
    let reach = (drop.x - at.x).hypot(drop.y - at.y);
    let turn = Rot2::from_angle(hand_angle(pickup, drop));
    let pivot = frame.camera.to_screen(frame.area, at);
    let scale = frame.camera.scale as f32;
    let parts = [
        (Variant::HandBase, 0.0, HAND_BASE_SHARE),
        (Variant::HandOpen, HAND_BASE_SHARE, 1.0),
    ];
    for (variant, from, to) in parts {
        let Some(image) = map.sprites.get(name, variant) else {
            continue;
        };
        let Some(texture) = sprites.get(frame.painter.ctx(), image) else {
            continue;
        };
        let half = image.size[0] * scale / 2.0;
        let along = |share: f64| pivot.y - (reach * share) as f32 * scale;
        // Drawn pointing north, then turned.
        let rect = Rect::from_min_max(pos2(pivot.x - half, along(to)), pos2(pivot.x + half, along(from)));
        let mut mesh = Mesh::with_texture(texture);
        mesh.add_rect_with_uv(rect, full_uv(), tint);
        mesh.rotate(turn, pivot);
        frame.painter.add(Shape::mesh(mesh));
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::{FRAC_PI_2, PI};

    use super::*;

    #[test]
    fn the_hand_points_from_pickup_to_drop() {
        let origin = Position::default();
        let angle = |x, y| hand_angle(origin, Position::new(x, y));
        assert_eq!(angle(0.0, -1.0), 0.0);
        assert_eq!(angle(1.0, 0.0), FRAC_PI_2);
        assert_eq!(angle(0.0, 1.0), PI);
        assert_eq!(angle(-1.0, 0.0), -FRAC_PI_2);
    }

    fn tiny_sprite() -> SpriteImage {
        let mut png = Vec::new();
        image::RgbaImage::new(1, 1)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        SpriteImage {
            png,
            width: 1,
            height: 1,
            size: [1.0, 1.0],
            shift: [0.0, 0.0],
        }
    }

    #[test]
    fn sprites_are_decoded_within_a_budget_a_frame() {
        let images: Vec<_> = (0..SPRITE_UPLOADS_PER_FRAME + 5).map(|_| tiny_sprite()).collect();
        let mut sprites = SpriteTextures::default();
        let ctx = Context::default();
        let frame = |sprites: &mut SpriteTextures| {
            let mut output = ctx.run_ui(eframe::egui::RawInput::default(), |ui| {
                sprites.begin_frame();
                for image in &images {
                    sprites.get(ui.ctx(), image);
                }
            });
            // Nothing paints here, so the uploads are not applied.
            output.textures_delta.clear();
        };
        frame(&mut sprites);
        assert_eq!(sprites.textures.len(), SPRITE_UPLOADS_PER_FRAME);
        frame(&mut sprites);
        assert_eq!(sprites.textures.len(), images.len());
        assert!(sprites.textures.values().all(Option::is_some));
    }

    #[test]
    fn entity_icons_before_item_icons() {
        let icon = |png: &[u8]| IconEntry {
            png: png.to_vec(),
            color: [0; 4],
        };
        let icons = HashMap::from([
            ("icon.e.a".to_string(), icon(&[1])),
            ("icon.i.a".to_string(), icon(&[1])),
            ("icon.e.b".to_string(), icon(&[])),
            ("icon.i.b".to_string(), icon(&[1])),
        ]);
        assert_eq!(icon_name(&icons, "a").as_deref(), Some("icon.e.a"));
        assert_eq!(icon_name(&icons, "b").as_deref(), Some("icon.i.b"));
        assert_eq!(icon_name(&icons, "c"), None);
    }
}
