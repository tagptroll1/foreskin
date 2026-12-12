//! Where an inserter picks up and drops.

use crate::geometry::{Position, TilePosition};
use crate::plan::PlanDirection;
use crate::snapshot::InserterPrototype;

/// An offset given facing north, turned clockwise to face `direction`.
pub fn rotated(offset: Position, direction: PlanDirection) -> Position {
    let Position { x, y } = offset;
    match direction {
        PlanDirection::North => Position::new(x, y),
        PlanDirection::East => Position::new(-y, x),
        PlanDirection::South => Position::new(-x, -y),
        PlanDirection::West => Position::new(y, -x),
    }
}

/// The tiles an inserter on `tile` picks up from and drops on.
pub fn reach(
    tile: TilePosition,
    direction: PlanDirection,
    prototype: &InserterPrototype,
) -> (TilePosition, TilePosition) {
    let center = Position::new(f64::from(tile.x) + 0.5, f64::from(tile.y) + 0.5);
    let tile_of = |offset: Position| {
        let turned = rotated(offset, direction);
        Position::new(center.x + turned.x, center.y + turned.y).tile()
    };
    (tile_of(prototype.pickup_offset), tile_of(prototype.drop_offset))
}
