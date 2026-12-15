//! Planned entities over the built ones, the ghost of the place tool, the selection and what
//! the tooltip says.

use std::f32::consts::TAU;

use eframe::egui::emath::Rot2;
use eframe::egui::{Align2, Color32, FontId, Painter, Rect, Stroke, StrokeKind, vec2};
use foreskin_data::model::DataCache;
use foreskin_map::geometry::Position;
use foreskin_map::plan::{BeltTiles, Plan, PlannedEntity, Site, describe_planned, plan_variants};
use foreskin_map::view::{NameKind, entity_color};

use super::{Drag, Planner, Tool, belt, flow_labels, inserters, paint_blocks, spanned};
use crate::map::entities::{Frame, SpriteTextures, full_uv, paint_hand, paint_recipe_icon};
use crate::map::hover::display_name;
use crate::map::icons::{EntityIcons, RecipeIcons};
use crate::map::job::LoadedMap;

/// Multiplied onto the pictures of planned entities: plan and built are told apart.
const PLANNED: Color32 = Color32::from_rgb(170, 205, 255);
/// The same for the ghost and a drag's preview, see-through.
const GHOST: Color32 = Color32::from_rgba_premultiplied(70, 95, 128, 128);
const BLOCKED: Color32 = Color32::from_rgba_premultiplied(128, 50, 50, 128);
/// Planned entities the deconstruction box would remove.
const DECON: Color32 = Color32::from_rgb(255, 110, 110);
const SELECTED: Color32 = Color32::from_rgb(255, 210, 40);

fn multiply(color: [u8; 4], tint: Color32) -> Color32 {
    let [r, g, b, _] = color;
    let channel = |value: u8, by: u8| ((u16::from(value) * u16::from(by)) / 255) as u8;
    Color32::from_rgba_premultiplied(
        channel(r, tint.r()),
        channel(g, tint.g()),
        channel(b, tint.b()),
        tint.a(),
    )
}

fn footprint_rect(frame: Frame<'_>, entity: &PlannedEntity) -> Rect {
    frame.camera.screen_rect(frame.area, entity.footprint().world())
}

/// What is needed to picture planned entities.
struct Pictures<'a> {
    map: Option<&'a LoadedMap>,
    /// `None` while no map is loaded, so no sprites are.
    sprites: Option<&'a mut SpriteTextures>,
}

fn paint_entity(
    (icons, recipe_icons): (&mut EntityIcons, &mut RecipeIcons),
    frame: Frame<'_>,
    pictures: &mut Pictures<'_>,
    entity: &PlannedEntity,
    tiles: Option<&BeltTiles<'_>>,
    tint: Color32,
) {
    let center = entity.footprint().center();
    let rect = footprint_rect(frame, entity);
    let map = pictures.map;
    let prototype = map.and_then(|map| map.snapshot.prototype(map.snapshot.prototype_id(&entity.name)?));
    let mut drawn = false;
    if let (Some(map), Some(prototype), Some(sprites)) = (map, prototype, pictures.sprites.as_deref_mut())
        && frame.sprites_shown()
    {
        for variant in plan_variants(&prototype.kind, entity, tiles) {
            let Some(image) = map.sprites.get(&entity.name, variant) else {
                continue;
            };
            let Some(texture) = sprites.get(frame.painter.ctx(), image) else {
                continue;
            };
            let shifted = Position::new(
                center.x + f64::from(image.shift[0]),
                center.y + f64::from(image.shift[1]),
            );
            let size = vec2(image.size[0], image.size[1]) * frame.camera.scale as f32;
            let at = Rect::from_center_size(frame.camera.to_screen(frame.area, shifted), size);
            frame.painter.image(texture, at, full_uv(), tint);
            drawn = true;
        }
        if let Some(inserter) = prototype.inserter {
            let turn = Rot2::from_angle(f32::from(entity.direction.direction().0) * TAU / 16.0);
            let reach = |offset: Position| {
                let turned = turn * vec2(offset.x as f32, offset.y as f32);
                Position::new(center.x + f64::from(turned.x), center.y + f64::from(turned.y))
            };
            let ends = (reach(inserter.pickup_offset), reach(inserter.drop_offset));
            paint_hand(frame, map, sprites, center, &entity.name, ends, tint);
        }
    }
    if !drawn {
        let color = multiply(entity_color(prototype), tint);
        frame.painter.rect_filled(rect, 0.0, color);
        let stroke = Stroke::new(1.0, multiply([0, 0, 0, 255], tint));
        frame.painter.rect_stroke(rect, 0.0, stroke, StrokeKind::Inside);
        let icon = frame
            .data
            .and_then(|data| icons.get(frame.painter.ctx(), data, &entity.name));
        if let Some(icon) = icon {
            let side = rect.width().min(rect.height()) * 0.8;
            let at = Rect::from_center_size(rect.center(), vec2(side, side));
            frame.painter.image(icon, at, full_uv(), tint);
        }
    }
    if let Some(recipe) = &entity.recipe
        && frame.sprites_shown()
    {
        paint_recipe_icon(frame, recipe_icons, rect, recipe, tint);
    }
}

fn outline(frame: Frame<'_>, entity: &PlannedEntity, color: Color32) {
    let rect = footprint_rect(frame, entity);
    let stroke = Stroke::new(2.0, color);
    frame.painter.rect_stroke(rect, 0.0, stroke, StrokeKind::Inside);
}

/// North to south, so that tall pictures overlap as built ones do.
fn in_drawing_order(entities: &[PlannedEntity]) -> Vec<&PlannedEntity> {
    let mut ordered: Vec<&PlannedEntity> = entities.iter().collect();
    ordered.sort_by_key(|entity| (entity.position.y, entity.position.x));
    ordered
}

/// Draws `entities` moved by `(dx, dy)` tiles with `tint` multiplied on, as a faded copy: no
/// selection, no tools.
pub fn paint_copy(
    planner: &mut Planner,
    frame: Frame<'_>,
    (map, sprites): (Option<&LoadedMap>, Option<&mut SpriteTextures>),
    entities: &[PlannedEntity],
    (dx, dy): (i32, i32),
    tint: Color32,
) {
    let mut pictures = Pictures { map, sprites };
    let moved: Vec<PlannedEntity> = entities
        .iter()
        .map(|entity| {
            let mut moved = entity.clone();
            moved.position = foreskin_map::geometry::TilePosition::new(
                entity.position.x.saturating_add(dx),
                entity.position.y.saturating_add(dy),
            );
            moved
        })
        .collect();
    let shown = frame.camera.visible(frame.area).expanded(8.0);
    for entity in in_drawing_order(&moved) {
        if !entity.footprint().world().intersects(shown) {
            continue;
        }
        let icons = (&mut planner.icons, &mut planner.recipe_icons);
        paint_entity(icons, frame, &mut pictures, entity, None, tint);
    }
}

/// Draws the plan of the shown surface, and over it what the pointer is about to do.
pub fn paint(
    planner: &mut Planner,
    frame: Frame<'_>,
    map: Option<&LoadedMap>,
    sprites: Option<&mut SpriteTextures>,
    plan: &Plan,
    site: Site<'_>,
    pointer: Option<Position>,
) {
    let mut pictures = Pictures { map, sprites };
    let kind_of = |name: &str| {
        let snapshot = &map?.snapshot;
        Some(snapshot.prototype(snapshot.prototype_id(name)?)?.kind.as_str())
    };
    let tiles = BeltTiles::new(plan.entities(site.surface), kind_of);
    let tiles = Some(&tiles);
    let shown = frame.camera.visible(frame.area).expanded(8.0);
    let moving = planner.moving(plan, site);
    let held = |entity: &&PlannedEntity| moving.is_some() && planner.selection.contains(&entity.id);
    let doomed = planner.decon_marked(plan, site.surface);
    for entity in in_drawing_order(plan.entities(site.surface)) {
        if !entity.footprint().world().intersects(shown) || held(&entity) {
            continue;
        }
        let icons = (&mut planner.icons, &mut planner.recipe_icons);
        let tint = if doomed.contains(&entity.id) { DECON } else { PLANNED };
        paint_entity(icons, frame, &mut pictures, entity, tiles, tint);
        if planner.selection.contains(&entity.id) {
            outline(frame, entity, SELECTED);
        }
    }
    if let Some((moved, free)) = moving {
        for entity in &moved {
            let tint = if free { GHOST } else { BLOCKED };
            let icons = (&mut planner.icons, &mut planner.recipe_icons);
            paint_entity(icons, frame, &mut pictures, entity, None, tint);
            outline(frame, entity, if free { SELECTED } else { Color32::RED });
        }
    }
    paint_blocks::paint(planner, frame, plan, site);
    belt::paint(planner, frame, plan, site, pointer);
    flow_labels::paint(planner, frame, plan, site);
    if let Some((ghosts, free)) = pointer.and_then(|point| planner.block_ghost(plan, site, point)) {
        let (tint, edge) = if free {
            (GHOST, Color32::LIGHT_BLUE)
        } else {
            (BLOCKED, Color32::RED)
        };
        for ghost in &ghosts {
            let icons = (&mut planner.icons, &mut planner.recipe_icons);
            paint_entity(icons, frame, &mut pictures, ghost, None, tint);
            outline(frame, ghost, edge);
        }
    }
    if let Some((ghosts, free)) = pointer.and_then(|point| planner.template_ghost(plan, site, point)) {
        let (tint, edge) = if free {
            (GHOST, Color32::LIGHT_BLUE)
        } else {
            (BLOCKED, Color32::RED)
        };
        for ghost in &ghosts {
            let icons = (&mut planner.icons, &mut planner.recipe_icons);
            paint_entity(icons, frame, &mut pictures, ghost, None, tint);
            outline(frame, ghost, edge);
        }
    }
    if let Some((ghosts, free)) = pointer.and_then(|point| planner.copy_ghost(plan, site, point)) {
        let (tint, edge) = if free {
            (GHOST, Color32::LIGHT_BLUE)
        } else {
            (BLOCKED, Color32::RED)
        };
        for ghost in &ghosts {
            let icons = (&mut planner.icons, &mut planner.recipe_icons);
            paint_entity(icons, frame, &mut pictures, ghost, None, tint);
            outline(frame, ghost, edge);
        }
    }
    let ghost = pointer.and_then(|point| planner.ghost(plan, site, point));
    if let Some((ghost, free)) = ghost {
        let (tint, edge) = if free {
            (GHOST, Color32::LIGHT_BLUE)
        } else {
            (BLOCKED, Color32::RED)
        };
        let icons = (&mut planner.icons, &mut planner.recipe_icons);
        paint_entity(icons, frame, &mut pictures, &ghost, None, tint);
        outline(frame, &ghost, edge);
        inserters::paint_markers(frame, site, &ghost);
    }
    let select_fill = Color32::from_rgba_premultiplied(20, 40, 60, 40);
    let decon_fill = Color32::from_rgba_premultiplied(60, 15, 15, 60);
    let boxed = match planner.drag {
        Some(Drag::Select { from, to }) => Some((from, to, select_fill, Color32::LIGHT_BLUE)),
        Some(Drag::Decon { from, to }) => Some((from, to, decon_fill, Color32::RED)),
        _ => None,
    };
    if let Some((from, to, fill, edge)) = boxed {
        let rect = frame.camera.screen_rect(frame.area, spanned(from, to));
        frame.painter.rect_filled(rect, 0.0, fill);
        let stroke = Stroke::new(1.0, edge);
        frame.painter.rect_stroke(rect, 0.0, stroke, StrokeKind::Inside);
    }
}

/// Why the last command was refused, at the bottom of the map.
pub fn paint_status(planner: &Planner, painter: &Painter, area: Rect) {
    let Some(status) = &planner.status else {
        return;
    };
    let at = area.left_bottom() + vec2(8.0, -8.0);
    let font = FontId::proportional(14.0);
    let galley = painter.layout_no_wrap(status.clone(), font, Color32::WHITE);
    let rect = Align2::LEFT_BOTTOM.anchor_size(at, galley.size());
    painter.rect_filled(rect.expand(4.0), 3.0, Color32::from_rgb(120, 30, 30));
    painter.galley(rect.min, galley, Color32::WHITE);
}

/// The tooltip of the planned entity at a point. `Some` and empty while the place tool is
/// held, which wants no tooltip over its ghost.
pub fn tooltip(
    planner: &Planner,
    plan: &Plan,
    site: Site<'_>,
    point: Position,
    data: Option<&DataCache>,
) -> Option<Vec<String>> {
    if planner.tool != Tool::Select {
        return Some(Vec::new());
    }
    if let Some(lines) = paint_blocks::port_lines(planner, plan, site.surface, point, data) {
        return Some(lines);
    }
    let id = plan.entity_at(site.surface, point)?;
    let entity = plan.entity(site.surface, id)?;
    let display = |kind: NameKind, name: &str| data.and_then(|data| display_name(data, kind, name));
    let mut lines = describe_planned(site.map, entity, &display);
    lines.extend(inserters::tooltip_line(site, entity, planner.hands()));
    Some(lines)
}
