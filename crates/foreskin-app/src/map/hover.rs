//! The tooltip over the map.

use eframe::egui;
use foreskin_data::model::{DataCache, DataObject};
use foreskin_map::geometry::Position;
use foreskin_map::inserter::{HandSizes, max_line, max_rate};
use foreskin_map::snapshot::{MapSnapshot, SurfaceId};
use foreskin_map::view::{NameKind, describe, entity_at};

/// What the preset calls something, if it knows it.
pub(super) fn display_name(data: &DataCache, kind: NameKind, name: &str) -> Option<String> {
    let item = || data.items().get(name).map(|&id| data[id].friendly_name().to_string());
    match kind {
        NameKind::Entity => data
            .assemblers()
            .get(name)
            .or_else(|| data.beacons().get(name))
            .map(|&id| data[id].friendly_name().to_string())
            .or_else(item),
        NameKind::Recipe => data.recipes().get(name).map(|&id| data[id].friendly_name().to_string()),
        NameKind::Item => item(),
    }
}

/// The entity at a point, else the tile; nothing off the charted world.
pub fn lines(
    snapshot: &MapSnapshot,
    surface: SurfaceId,
    point: Position,
    data: Option<&DataCache>,
    hands: HandSizes,
) -> Vec<String> {
    let Some(charted) = snapshot.surface(surface) else {
        return Vec::new();
    };
    let display = |kind: NameKind, name: &str| data.and_then(|data| display_name(data, kind, name));
    match entity_at(snapshot, charted, point).and_then(|id| charted.entity(id)) {
        Some(entity) => {
            let mut lines = describe(snapshot, entity, &display);
            // No flow is solved for built inserters: what they can move, by the setting or their
            // own override.
            let prototype = snapshot.prototype(entity.prototype);
            if let Some(inserter) = prototype.and_then(|prototype| prototype.inserter) {
                lines.push(max_line(max_rate(&inserter, hands, entity.details.hand_override())));
            }
            lines
        }
        None => snapshot
            .tile_at(surface, point.tile())
            .map(|tile| tile.name.clone())
            .into_iter()
            .collect(),
    }
}

pub fn show(response: egui::Response, lines: Vec<String>) {
    let Some((title, rest)) = lines.split_first() else {
        return;
    };
    response.on_hover_ui_at_pointer(|ui| {
        ui.strong(title);
        for line in rest {
            ui.label(line);
        }
    });
}
