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

/// An `f64` ordered by `total_cmp`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Total(f64);

impl Eq for Total {}

impl PartialOrd for Total {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Total {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// Sorts entities of a surface, bottom first. The key is made once an entity, not once a
/// comparison. An id the surface lacks sorts as `Other` at (0, 0).
pub fn sort_for_drawing(snapshot: &MapSnapshot, surface: &Surface, ids: &mut [EntityId]) {
    ids.sort_by_cached_key(|&id| {
        let Some(entity) = surface.entity(id) else {
            return (DrawLayer::Other, Total(0.0), Total(0.0), id.0);
        };
        let layer = snapshot
            .prototype(entity.prototype)
            .map_or(DrawLayer::Other, |prototype| draw_layer(&prototype.kind));
        (layer, Total(entity.position.y), Total(entity.position.x), id.0)
    });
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

    #[test]
    fn the_cached_key_orders_like_compare() {
        const NAMES: [&str; 5] = ["inserter", "assembler", "belt", "ore", "splitter"];
        let mut seed = 12345_u64;
        let mut next = move || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005);
            seed = seed.wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as u32
        };
        // A coarse grid, so that many entities share a row or a spot.
        let placed: Vec<_> = (0..1000)
            .map(|_| {
                let name = NAMES[next() as usize % NAMES.len()];
                entity(name, f64::from(next() % 40) - 10.0, f64::from(next() % 40) - 10.0)
            })
            .collect();
        let snapshot = snapshot(placed);
        let surface = &snapshot.surfaces[0];
        let ids: Vec<EntityId> = (0..1000).map(EntityId).collect();
        let mut expected = ids.clone();
        expected.sort_unstable_by(|&a, &b| compare(&snapshot, surface, a, b));
        let mut sorted = ids.into_iter().rev().collect::<Vec<_>>();
        sort_for_drawing(&snapshot, surface, &mut sorted);
        assert_eq!(sorted, expected);
    }
}
