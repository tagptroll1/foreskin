//! What the canvas draws over the plan of a template: beacon reach, power supply and wires,
//! reach counts, and the boundaries of the segment. [`Overlay::build`] puts the numbers together
//! from the geometry of `foreskin_template`; [`paint`] only draws them.

use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};
use foreskin_map::geometry::Position;
use foreskin_map::plan::PlanId;
use foreskin_template::geometry::{Rect as Tiles, offset};
use foreskin_template::stats::wire_linked;
use foreskin_template::{Axis, Repeat, Stats, Template};

use crate::map::camera::Camera;

/// Beacon colours, one per beacon prototype.
const PALETTE: [[u8; 3]; 4] = [[70, 160, 255], [255, 150, 50], [120, 220, 120], [220, 100, 220]];
const SUPPLY: [u8; 3] = [255, 230, 90];
const WIRE: Color32 = Color32::from_rgb(230, 150, 70);
const BOUNDARY: Color32 = Color32::from_rgb(200, 200, 210);
/// Tiles the boundary lines reach beyond the segment.
const BOUNDARY_MARGIN: f64 = 2.0;
const COUNT_FONT: f32 = 14.0;

/// The two checkboxes above the stats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Toggles {
    pub beacon_range: bool,
    pub power: bool,
}

impl Default for Toggles {
    fn default() -> Self {
        Self {
            beacon_range: true,
            power: true,
        }
    }
}

/// A line between two points in tiles.
pub type Line = ((f64, f64), (f64, f64));

#[derive(Debug, Clone, PartialEq)]
pub struct BeaconArea {
    pub id: PlanId,
    /// 0 is the segment, -1 and 1 its neighbours.
    pub copy: i32,
    pub footprint: Tiles,
    pub reach: Tiles,
    /// Index into the beacon prototypes of the template, sorted by name.
    pub color: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Overlay {
    pub beacons: Vec<BeaconArea>,
    /// The supply squares of the poles of the copies.
    pub supplies: Vec<(i32, Tiles)>,
    pub wires: Vec<Line>,
    /// Centre of each crafter of the segment and the beacons reaching it.
    pub counts: Vec<((f64, f64), u32)>,
    pub unpowered: Vec<Tiles>,
    /// Start and end of the segment, with a repeat.
    pub boundaries: Vec<Line>,
}

/// The tile offsets of the copies before and after the segment.
pub fn ghost_offsets(repeat: Repeat) -> [(i32, i32); 2] {
    [offset(repeat, -1), offset(repeat, 1)]
}

/// The lines at the start and the end of copy 0, across the segment.
pub fn boundaries(template: &Template, repeat: Repeat) -> Vec<Line> {
    let rects: Vec<Tiles> = template.entities.iter().map(|entity| Tiles::of(entity, 0, 0)).collect();
    if rects.is_empty() {
        return Vec::new();
    }
    let low = |pick: fn(&Tiles) -> f64| rects.iter().map(pick).fold(f64::INFINITY, f64::min);
    let high = |pick: fn(&Tiles) -> f64| rects.iter().map(pick).fold(f64::NEG_INFINITY, f64::max);
    let period = f64::from(repeat.period);
    match repeat.axis {
        Axis::Horizontal => {
            let (from, to) = (low(|r| r.min_y) - BOUNDARY_MARGIN, high(|r| r.max_y) + BOUNDARY_MARGIN);
            let start = low(|r| r.min_x);
            vec![
                ((start, from), (start, to)),
                ((start + period, from), (start + period, to)),
            ]
        }
        Axis::Vertical => {
            let (from, to) = (low(|r| r.min_x) - BOUNDARY_MARGIN, high(|r| r.max_x) + BOUNDARY_MARGIN);
            let start = low(|r| r.min_y);
            vec![
                ((from, start), (to, start)),
                ((from, start + period), (to, start + period)),
            ]
        }
    }
}

impl Overlay {
    /// The shapes of `template` (as the stats saw it) and its two neighbours.
    pub fn build(template: &Template, stats: &Stats) -> Self {
        let copies = if template.repeat.is_some() { -1..=1 } else { 0..=0 };
        let types = template.beacon_types();
        let mut overlay = Self::default();
        let mut poles: Vec<(Tiles, f64)> = Vec::new();
        for copy in copies {
            let (dx, dy) = template.repeat.map_or((0, 0), |repeat| offset(repeat, copy));
            for entity in &template.entities {
                let Some(facts) = template.prototypes.get(&entity.name) else {
                    continue;
                };
                let footprint = Tiles::of(entity, dx, dy);
                if let Some(distance) = facts.beacon_supply_distance {
                    let color = types.iter().position(|name| *name == entity.name).unwrap_or(0);
                    overlay.beacons.push(BeaconArea {
                        id: entity.id,
                        copy,
                        footprint,
                        reach: footprint.grown(distance),
                        color,
                    });
                }
                if let Some(half) = facts.pole_supply_distance {
                    overlay.supplies.push((copy, footprint.supply_square(half)));
                    poles.push((footprint, facts.pole_wire_distance.unwrap_or(0.0)));
                }
            }
        }
        for (at, (a, a_wire)) in poles.iter().enumerate() {
            for (b, b_wire) in &poles[at + 1..] {
                if wire_linked(*a, *a_wire, *b, *b_wire) {
                    overlay.wires.push((a.center(), b.center()));
                }
            }
        }
        for entity in &template.entities {
            let rect = Tiles::of(entity, 0, 0);
            if let Some(&(_, count)) = stats.reach.iter().find(|(id, _)| *id == entity.id) {
                overlay.counts.push((rect.center(), count));
            }
            if stats.unpowered.contains(&entity.id) {
                overlay.unpowered.push(rect);
            }
        }
        if let Some(repeat) = template.repeat {
            overlay.boundaries = boundaries(template, repeat);
        }
        overlay
    }
}

/// What a frame of drawing needs besides the overlay.
pub struct Look<'a> {
    pub camera: Camera,
    pub area: Rect,
    pub toggles: Toggles,
    pub pointer: Option<Position>,
    pub selection: &'a [PlanId],
}

fn screen(look: &Look<'_>, rect: Tiles) -> Rect {
    let at = |x: f64, y: f64| look.camera.to_screen(look.area, Position::new(x, y));
    Rect::from_min_max(at(rect.min_x, rect.min_y), at(rect.max_x, rect.max_y))
}

fn point(look: &Look<'_>, (x, y): (f64, f64)) -> Pos2 {
    look.camera.to_screen(look.area, Position::new(x, y))
}

fn tint([r, g, b]: [u8; 3], alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, alpha)
}

fn strong(look: &Look<'_>, beacon: &BeaconArea) -> bool {
    if beacon.copy != 0 {
        return false;
    }
    let hovered = look.pointer.is_some_and(|p| {
        (beacon.footprint.min_x..beacon.footprint.max_x).contains(&p.x)
            && (beacon.footprint.min_y..beacon.footprint.max_y).contains(&p.y)
    });
    hovered || look.selection.contains(&beacon.id)
}

fn paint_beacons(painter: &Painter, look: &Look<'_>, overlay: &Overlay) {
    // Faint ones first so the strong ones are on top.
    for pass_strong in [false, true] {
        for beacon in &overlay.beacons {
            if strong(look, beacon) != pass_strong {
                continue;
            }
            let rgb = PALETTE[beacon.color % PALETTE.len()];
            let (fill, edge) = match (pass_strong, beacon.copy) {
                (true, _) => (70, 230),
                (false, 0) => (18, 80),
                (false, _) => (10, 45),
            };
            let rect = screen(look, beacon.reach);
            painter.rect_filled(rect, 0.0, tint(rgb, fill));
            painter.rect_stroke(rect, 0.0, Stroke::new(1.0, tint(rgb, edge)), StrokeKind::Inside);
        }
    }
    for &(center, count) in &overlay.counts {
        let at = point(look, center);
        let font = FontId::proportional(COUNT_FONT);
        let text = count.to_string();
        for (dx, dy) in [
            (-1.0, 0.0),
            (1.0, 0.0),
            (0.0, -1.0),
            (0.0, 1.0),
            (-1.0, -1.0),
            (1.0, 1.0),
        ] {
            let shifted = at + eframe::egui::vec2(dx, dy);
            painter.text(shifted, Align2::CENTER_CENTER, &text, font.clone(), Color32::BLACK);
        }
        painter.text(at, Align2::CENTER_CENTER, text, font, Color32::WHITE);
    }
}

fn paint_power(painter: &Painter, look: &Look<'_>, overlay: &Overlay) {
    for &(copy, square) in &overlay.supplies {
        let (fill, edge) = if copy == 0 { (28, 110) } else { (12, 50) };
        let rect = screen(look, square);
        painter.rect_filled(rect, 0.0, tint(SUPPLY, fill));
        painter.rect_stroke(rect, 0.0, Stroke::new(1.0, tint(SUPPLY, edge)), StrokeKind::Inside);
    }
    for &(a, b) in &overlay.wires {
        painter.line_segment([point(look, a), point(look, b)], Stroke::new(1.0, WIRE));
    }
    for &rect in &overlay.unpowered {
        painter.rect_stroke(
            screen(look, rect),
            0.0,
            Stroke::new(2.0, Color32::RED),
            StrokeKind::Inside,
        );
    }
}

/// Draws the overlays that are on, and the boundaries.
pub fn paint(painter: &Painter, look: &Look<'_>, overlay: &Overlay) {
    if look.toggles.power {
        paint_power(painter, look, overlay);
    }
    if look.toggles.beacon_range {
        paint_beacons(painter, look, overlay);
    }
    for &(from, to) in &overlay.boundaries {
        let line = [point(look, from), point(look, to)];
        painter.extend(Shape::dashed_line(&line, Stroke::new(1.5, BOUNDARY), 8.0, 6.0));
    }
}

#[cfg(test)]
mod tests;
