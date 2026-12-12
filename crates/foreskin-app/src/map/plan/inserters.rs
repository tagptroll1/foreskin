//! Inserters on the map: the pickup and drop markers of the ghost, the "Hand size" field of the
//! panel and the maximum in the tooltip. Throughput itself is `foreskin_map::inserter`.

use eframe::egui::{self, Color32};
use foreskin_map::geometry::Position;
use foreskin_map::inserter::{HandSizes, MAX_HAND_SIZE, max_line, max_rate, rotated};
use foreskin_map::plan::{PlanId, PlannedEntity, Settings, Site};
use foreskin_map::snapshot::InserterPrototype;

use super::{Edit, Planner};
use crate::map::entities::Frame;

const PICKUP: Color32 = Color32::from_rgb(70, 220, 90);
const DROP: Color32 = Color32::from_rgb(240, 70, 60);
/// Marker radius in tiles.
const MARKER: f32 = 0.14;

/// The inserter prototype of a name, if it is one.
pub(super) fn prototype(site: Site<'_>, name: &str) -> Option<InserterPrototype> {
    let map = site.map?;
    map.prototype(map.prototype_id(name)?)?.inserter
}

/// Where the arm picks up and drops, in world units.
fn ends(entity: &PlannedEntity, prototype: &InserterPrototype) -> (Position, Position) {
    let center = entity.footprint().center();
    let at = |offset: Position| {
        let turned = rotated(offset, entity.direction);
        Position::new(center.x + turned.x, center.y + turned.y)
    };
    (at(prototype.pickup_offset), at(prototype.drop_offset))
}

/// Small markers on the tiles a placed inserter reaches: pickup green, drop red.
pub(super) fn paint_markers(frame: Frame<'_>, site: Site<'_>, entity: &PlannedEntity) {
    let Some(prototype) = prototype(site, &entity.name) else {
        return;
    };
    let (pickup, drop) = ends(entity, &prototype);
    let radius = MARKER * frame.camera.scale as f32;
    for (at, color) in [(pickup, PICKUP), (drop, DROP)] {
        let tile = at.tile();
        let center = Position::new(f64::from(tile.x) + 0.5, f64::from(tile.y) + 0.5);
        let point = frame.camera.to_screen(frame.area, center);
        frame.painter.circle_filled(point, radius, color);
        frame
            .painter
            .circle_stroke(point, radius, egui::Stroke::new(1.0, Color32::BLACK));
    }
}

/// The maximum line of a planned inserter's tooltip.
pub(super) fn tooltip_line(site: Site<'_>, entity: &PlannedEntity, hands: HandSizes) -> Option<String> {
    let prototype = prototype(site, &entity.name)?;
    let hand = Settings::hand_size(entity.settings.as_ref());
    Some(max_line(max_rate(&prototype, hands, hand)))
}

/// "Hand size" and the maximum of the selected inserter; whether the plan changed.
pub(super) fn inserter_inspector(planner: &mut Planner, ui: &mut egui::Ui, edit: &mut Edit<'_>, id: PlanId) -> bool {
    let Some(entity) = edit.plan.entity(edit.site.surface, id) else {
        return false;
    };
    let Some(prototype) = prototype(edit.site, &entity.name) else {
        return false;
    };
    let hands = planner.hands();
    let set = Settings::hand_size(entity.settings.as_ref());
    let setting = if prototype.bulk { hands.bulk } else { hands.normal };
    let mut text = set.map(|size| size.to_string()).unwrap_or_default();
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label("Hand size");
        let field = egui::TextEdit::singleline(&mut text)
            .hint_text(format!("{setting} (setting)"))
            .desired_width(70.0);
        changed = ui.add(field).changed();
    });
    ui.label(max_line(max_rate(&prototype, hands, set)));
    if !changed {
        return false;
    }
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    let parsed = digits.parse::<u32>().ok();
    let chosen = parsed.map(|size| size.clamp(1, MAX_HAND_SIZE));
    let settings = chosen.map(|hand_size| Settings::Inserter {
        hand_size: Some(hand_size),
    });
    let result = edit.apply(|plan, site| plan.set_settings(site.surface, id, settings));
    planner.report(result).is_some()
}
