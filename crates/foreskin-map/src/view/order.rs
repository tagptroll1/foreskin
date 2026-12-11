//! The order entities are drawn in: later ones cover earlier ones.

use std::cmp::Ordering;

use crate::snapshot::{EntityId, MapSnapshot, Surface};

/// Bottom first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DrawLayer {
    Resource,
    /// Belts, undergrounds, splitters and loaders.
    Belt,
    Other,
    /// Their arms reach over the neighbours.
    Inserter,
}

const BELT_KINDS: [&str; 7] = [
    "transport-belt",
    "underground-belt",
    "splitter",
    "lane-splitter",
    "loader",
    "loader-1x1",
    "linked-belt",
];

/// The layer of a prototype type.
pub fn draw_layer(kind: &str) -> DrawLayer {
    match kind {
        "resource" => DrawLayer::Resource,
        belt if BELT_KINDS.contains(&belt) => DrawLayer::Belt,
        "inserter" => DrawLayer::Inserter,
        _ => DrawLayer::Other,
    }
}

/// By layer, then north to south, then west to east.
pub(super) fn compare(snapshot: &MapSnapshot, surface: &Surface, a: EntityId, b: EntityId) -> Ordering {
    let key = |id: EntityId| {
        surface.entity(id).map(|entity| {
            let layer = snapshot
                .prototype(entity.prototype)
                .map_or(DrawLayer::Other, |prototype| draw_layer(&prototype.kind));
            (layer, entity.position)
        })
    };
    match (key(a), key(b)) {
        (Some((layer_a, at_a)), Some((layer_b, at_b))) => layer_a
            .cmp(&layer_b)
            .then_with(|| at_a.y.total_cmp(&at_b.y))
            .then_with(|| at_a.x.total_cmp(&at_b.x))
            .then_with(|| a.0.cmp(&b.0)),
        _ => a.0.cmp(&b.0),
    }
}

/// Sorts entities of a surface, bottom first.
pub fn sort_for_drawing(snapshot: &MapSnapshot, surface: &Surface, ids: &mut [EntityId]) {
    ids.sort_unstable_by(|&a, &b| compare(snapshot, surface, a, b));
}

#[cfg(test)]
mod tests {
    use super::super::testing::{entity, snapshot};
    use super::*;

    #[test]
    fn resources_then_belts_then_the_rest_then_inserters() {
        let snapshot = snapshot(vec![
            entity("inserter", 0.5, 0.5),
            entity("assembler", 8.5, 5.5),
            entity("assembler", 2.5, 5.5),
            entity("belt", 0.5, 9.5),
            entity("assembler", 4.5, 1.5),
            entity("ore", 3.5, 20.5),
            entity("splitter", 1.0, 3.5),
        ]);
        let surface = &snapshot.surfaces[0];
        let mut ids: Vec<EntityId> = (0..7).map(EntityId).collect();
        sort_for_drawing(&snapshot, surface, &mut ids);
        let order: Vec<u32> = ids.iter().map(|id| id.0).collect();
        assert_eq!(order, [5, 6, 3, 4, 2, 1, 0]);
    }
}
