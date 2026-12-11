//! The box an entity takes up on the map.

use super::WorldRect;
use crate::geometry::{BoundingBox, Direction, Position};
use crate::snapshot::{Entity, EntityPrototype, MapSnapshot};
use crate::sprites::Facing;

/// A side shorter than this is widened to a whole tile: resources and inserters have collision
/// boxes too small to see or to point at.
const SMALLEST_SIDE: f64 = 0.8;

/// The collision box of an entity turned this way, relative to its position.
pub fn turned_box(prototype: &EntityPrototype, direction: Direction) -> BoundingBox {
    let (low, high) = (prototype.collision_box.left_top, prototype.collision_box.right_bottom);
    let (left, top, right, bottom) = (low.x, low.y, high.x, high.y);
    let (left, top, right, bottom) = match Facing::of(direction) {
        Facing::North => (left, top, right, bottom),
        Facing::East => (-bottom, left, -top, right),
        Facing::South => (-right, -bottom, -left, -top),
        Facing::West => (top, -right, bottom, -left),
    };
    BoundingBox {
        left_top: Position::new(left, top),
        right_bottom: Position::new(right, bottom),
    }
}

/// [`turned_box`] with sides wide enough to see and to point at.
pub fn map_box(prototype: &EntityPrototype, direction: Direction) -> BoundingBox {
    let turned = turned_box(prototype, direction);
    let (left, top) = (turned.left_top.x, turned.left_top.y);
    let (right, bottom) = (turned.right_bottom.x, turned.right_bottom.y);
    let widen = |low: f64, high: f64| {
        if high - low < SMALLEST_SIDE {
            let middle = (low + high) / 2.0;
            (middle - 0.5, middle + 0.5)
        } else {
            (low, high)
        }
    };
    let ((left, right), (top, bottom)) = (widen(left, right), widen(top, bottom));
    BoundingBox {
        left_top: Position::new(left, top),
        right_bottom: Position::new(right, bottom),
    }
}

/// [`map_box`] on the surface. A tile around the position for an unknown prototype.
pub fn entity_box(snapshot: &MapSnapshot, entity: &Entity) -> WorldRect {
    let relative = snapshot.prototype(entity.prototype).map_or(
        BoundingBox {
            left_top: Position::new(-0.5, -0.5),
            right_bottom: Position::new(0.5, 0.5),
        },
        |prototype| map_box(prototype, entity.direction),
    );
    let at = entity.position;
    WorldRect::new(
        Position::new(at.x + relative.left_top.x, at.y + relative.left_top.y),
        Position::new(at.x + relative.right_bottom.x, at.y + relative.right_bottom.y),
    )
}

#[cfg(test)]
mod tests {
    use super::super::testing::prototype;
    use super::*;

    fn sides(prototype: &EntityPrototype, direction: Direction) -> [f64; 4] {
        let found = map_box(prototype, direction);
        [
            found.left_top.x,
            found.left_top.y,
            found.right_bottom.x,
            found.right_bottom.y,
        ]
    }

    #[test]
    fn turns_with_the_entity() {
        let mut lopsided = prototype("a", "assembling-machine", (-1.0, -2.0), (3.0, 4.0));
        assert_eq!(sides(&lopsided, Direction::NORTH), [-1.0, -2.0, 3.0, 4.0]);
        assert_eq!(sides(&lopsided, Direction::EAST), [-4.0, -1.0, 2.0, 3.0]);
        assert_eq!(sides(&lopsided, Direction::SOUTH), [-3.0, -4.0, 1.0, 2.0]);
        assert_eq!(sides(&lopsided, Direction::WEST), [-2.0, -3.0, 4.0, 1.0]);

        lopsided.collision_box = prototype("b", "resource", (-0.1, -0.1), (0.1, 0.1)).collision_box;
        assert_eq!(sides(&lopsided, Direction::NORTH), [-0.5, -0.5, 0.5, 0.5]);
    }
}
