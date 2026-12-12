//! The inserters of a plan, resolved to the tiles they reach and what they can move.

use super::reach::reach;
use super::throughput::{HandSizes, max_rate};
use crate::geometry::TilePosition;
use crate::plan::{Plan, PlanId, Settings};
use crate::snapshot::MapSnapshot;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedInserter {
    pub id: PlanId,
    pub pickup: TilePosition,
    pub drop: TilePosition,
    /// Items per second at most.
    pub max: f64,
}

/// The planned inserters of a surface; entries whose prototype the map does not know, or that is
/// not an inserter, are left out.
pub fn planned(plan: &Plan, surface: &str, map: &MapSnapshot, sizes: HandSizes) -> Vec<PlacedInserter> {
    let mut found = Vec::new();
    for entity in plan.entities(surface) {
        let prototype = map
            .prototype_id(&entity.name)
            .and_then(|id| map.prototype(id))
            .and_then(|prototype| prototype.inserter);
        let Some(prototype) = prototype else {
            continue;
        };
        let (pickup, drop) = reach(entity.position, entity.direction, &prototype);
        let hand = Settings::hand_size(entity.settings.as_ref());
        found.push(PlacedInserter {
            id: entity.id,
            pickup,
            drop,
            max: max_rate(&prototype, sizes, hand),
        });
    }
    found
}
