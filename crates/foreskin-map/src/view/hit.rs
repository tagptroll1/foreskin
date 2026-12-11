//! What is under a point.

use super::order::compare;
use super::{WorldRect, entity_box, visible_chunks};
use crate::geometry::{CHUNK_SIZE, Position};
use crate::snapshot::{EntityId, MapSnapshot, Surface};

/// The topmost entity whose box holds the point.
pub fn entity_at(snapshot: &MapSnapshot, surface: &Surface, point: Position) -> Option<EntityId> {
    // No entity reaches further than a chunk from its position.
    let around = WorldRect::new(point, point).expanded(f64::from(CHUNK_SIZE));
    visible_chunks(surface, around)
        .flat_map(|chunk| chunk.entities.clone())
        .map(EntityId)
        .filter(|&id| {
            surface
                .entity(id)
                .is_some_and(|entity| entity_box(snapshot, entity).contains(point))
        })
        .max_by(|&a, &b| compare(snapshot, surface, a, b))
}

#[cfg(test)]
mod tests {
    use super::super::testing::{entity, snapshot};
    use super::*;

    #[test]
    fn picks_the_top_entity() {
        // An ore under a 3x3 assembler spanning a chunk border, and an inserter on its edge.
        let snapshot = snapshot(vec![
            entity("ore", 31.5, 1.5),
            entity("assembler", 32.5, 1.5),
            entity("inserter", 33.5, 1.5),
        ]);
        let surface = &snapshot.surfaces[0];
        let at = |x: f64, y: f64| entity_at(&snapshot, surface, Position::new(x, y)).map(|id| id.0);

        // The assembler's box reaches from 31.3 to 33.7, into the chunk west of it.
        assert_eq!(at(31.5, 1.5), Some(1));
        // West of that box only the ore is there.
        assert_eq!(at(31.2, 1.5), Some(0));
        // The inserter is drawn over the assembler.
        assert_eq!(at(33.5, 1.5), Some(2));
        assert_eq!(at(32.5, 1.5), Some(1));
        // The north and west edges are inside, the south and east ones are not.
        assert_eq!(at(31.0, 1.0), Some(0));
        assert_eq!(at(31.0, 2.0), None);
        assert_eq!(at(34.0, 1.5), None);
        assert_eq!(at(32.5, 0.31), Some(1));
        assert_eq!(at(32.5, 0.29), None);
        assert_eq!(at(100.0, 100.0), None);
    }
}
