//! The tiles an entity takes up on the grid.

use super::model::PlanDirection;
use crate::geometry::{Position, TilePosition, TileRect};
use crate::view::WorldRect;

/// Whole tiles: the top left one and the size as turned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Footprint {
    pub position: TilePosition,
    pub width: u32,
    pub height: u32,
}

impl Footprint {
    /// `size` is the width and height facing north.
    pub fn new(position: TilePosition, size: (u32, u32), direction: PlanDirection) -> Self {
        let (width, height) = turned_size(size, direction);
        Self {
            position,
            width,
            height,
        }
    }

    pub fn rect(self) -> TileRect {
        let max = TilePosition::new(
            self.position.x.saturating_add_unsigned(self.width),
            self.position.y.saturating_add_unsigned(self.height),
        );
        TileRect::new(self.position, max)
    }

    pub fn world(self) -> WorldRect {
        let rect = self.rect();
        let point = |at: TilePosition| Position::new(f64::from(at.x), f64::from(at.y));
        WorldRect::new(point(rect.min), point(rect.max))
    }

    /// Where the game puts the position of an entity covering these tiles.
    pub fn center(self) -> Position {
        Position::new(
            f64::from(self.position.x) + f64::from(self.width) / 2.0,
            f64::from(self.position.y) + f64::from(self.height) / 2.0,
        )
    }

    pub fn overlaps(self, other: Self) -> bool {
        let (a, b) = (self.rect(), other.rect());
        a.min.x < b.max.x && b.min.x < a.max.x && a.min.y < b.max.y && b.min.y < a.max.y
    }

    pub fn tiles(self) -> impl Iterator<Item = TilePosition> {
        let rect = self.rect();
        (rect.min.y..rect.max.y).flat_map(move |y| (rect.min.x..rect.max.x).map(move |x| TilePosition::new(x, y)))
    }
}

pub fn turned_size((width, height): (u32, u32), direction: PlanDirection) -> (u32, u32) {
    if direction.is_sideways() {
        (height, width)
    } else {
        (width, height)
    }
}

/// The top left tile that puts a footprint of `size` (facing north) closest around `point`.
pub fn snap(point: Position, size: (u32, u32), direction: PlanDirection) -> TilePosition {
    let (width, height) = turned_size(size, direction);
    let axis = |at: f64, side: u32| (at - f64::from(side) / 2.0 + 0.5).floor() as i32;
    TilePosition::new(axis(point.x, width), axis(point.y, height))
}

/// Where the top left goes when a footprint turns a quarter around its centre. A centre that
/// does not fit the grid again (2x1) moves by half a tile; the division rounds towards zero so
/// that turning back and forth does not drift.
pub fn turned_position(position: TilePosition, size: (u32, u32), from: PlanDirection) -> TilePosition {
    let (width, height) = turned_size(size, from);
    let shift = (width as i32 - height as i32) / 2;
    TilePosition::new(position.x.saturating_add(shift), position.y.saturating_sub(shift))
}

/// Where the top left goes when a footprint facing `from` turns a quarter back (counter-
/// clockwise): the exact inverse of [`turned_position`].
pub fn turned_back_position(position: TilePosition, size: (u32, u32), from: PlanDirection) -> TilePosition {
    let (width, height) = turned_size(size, from.turned_back());
    let shift = (width as i32 - height as i32) / 2;
    TilePosition::new(position.x.saturating_sub(shift), position.y.saturating_add(shift))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NORTH: PlanDirection = PlanDirection::North;
    const EAST: PlanDirection = PlanDirection::East;

    fn at(x: i32, y: i32) -> TilePosition {
        TilePosition::new(x, y)
    }

    #[test]
    fn footprints_turn_with_the_entity() {
        for (size, north, east) in [
            ((1, 1), (1, 1), (1, 1)),
            ((2, 1), (2, 1), (1, 2)),
            ((3, 3), (3, 3), (3, 3)),
            ((5, 5), (5, 5), (5, 5)),
        ] {
            let turned = |direction| {
                let found = Footprint::new(at(0, 0), size, direction);
                (found.width, found.height)
            };
            assert_eq!(turned(NORTH), north);
            assert_eq!(turned(PlanDirection::South), north);
            assert_eq!(turned(EAST), east);
            assert_eq!(turned(PlanDirection::West), east);
        }
        let splitter = Footprint::new(at(-1, 2), (2, 1), EAST);
        assert_eq!(splitter.center(), Position::new(-0.5, 3.0));
        assert_eq!(splitter.tiles().collect::<Vec<_>>(), [at(-1, 2), at(-1, 3)]);
    }

    #[test]
    fn snaps_to_whole_tiles_around_the_point() {
        let point = Position::new(10.3, -4.8);
        assert_eq!(snap(point, (1, 1), NORTH), at(10, -5));
        assert_eq!(snap(point, (2, 1), NORTH), at(9, -5));
        assert_eq!(snap(point, (2, 1), EAST), at(10, -6));
        assert_eq!(snap(point, (3, 3), NORTH), at(9, -6));
        assert_eq!(snap(point, (5, 5), NORTH), at(8, -7));
    }

    #[test]
    fn turns_around_the_centre_without_drifting() {
        // A square stays; so does the odd half tile of a splitter.
        for size in [(1, 1), (3, 3), (5, 5), (2, 1)] {
            assert_eq!(turned_position(at(4, 4), size, NORTH), at(4, 4));
            assert_eq!(turned_position(at(4, 4), size, EAST), at(4, 4));
        }
        // 4x2 turns about its middle and back again.
        let turned = turned_position(at(0, 0), (4, 2), NORTH);
        assert_eq!(turned, at(1, -1));
        assert_eq!(turned_position(turned, (4, 2), EAST), at(0, 0));
    }
}
