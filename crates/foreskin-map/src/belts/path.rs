//! The tiles of a belt drawn by dragging from one tile to another.

use crate::geometry::{TilePosition, TileRect};
use crate::plan::PlanDirection;

/// A belt of a path: its tile and the way it carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PathTile {
    pub tile: TilePosition,
    pub direction: PlanDirection,
}

/// `tile` moved `count` tiles along `direction`.
pub fn stepped(tile: TilePosition, direction: PlanDirection, count: i32) -> TilePosition {
    let (dx, dy) = direction.delta();
    TilePosition::new(
        tile.x.saturating_add(dx.saturating_mul(count)),
        tile.y.saturating_add(dy.saturating_mul(count)),
    )
}

/// The way from one tile to the next one beside it, or past it.
fn heading(from: TilePosition, to: TilePosition) -> Option<PlanDirection> {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    if dx == 0 && dy == 0 {
        None
    } else if dx.abs() >= dy.abs() {
        Some(if dx > 0 {
            PlanDirection::East
        } else {
            PlanDirection::West
        })
    } else {
        Some(if dy > 0 {
            PlanDirection::South
        } else {
            PlanDirection::North
        })
    }
}

/// The tiles from `from` to `to` along a line when aligned, else an L: the first leg runs along
/// the drag's dominant axis (the horizontal one when it is a tie), the second one turns at the
/// corner tile `(to.x, from.y)` or `(from.x, to.y)`.
pub fn l_tiles(from: TilePosition, to: TilePosition) -> Vec<TilePosition> {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let horizontal_first = dx.abs() >= dy.abs();
    let corner = if horizontal_first {
        TilePosition::new(to.x, from.y)
    } else {
        TilePosition::new(from.x, to.y)
    };
    let mut tiles = line(from, corner);
    tiles.extend(line(corner, to).into_iter().skip(1));
    tiles
}

/// Every tile of an axis aligned line, both ends included.
fn line(from: TilePosition, to: TilePosition) -> Vec<TilePosition> {
    let Some(direction) = heading(from, to) else {
        return vec![from];
    };
    let length = (to.x - from.x).abs() + (to.y - from.y).abs();
    (0..=length).map(|count| stepped(from, direction, count)).collect()
}

/// The belts of tiles that follow each other: each carries to the next, the last one
/// `last` or, without it, as the one before.
pub fn directed(tiles: &[TilePosition], last: Option<PlanDirection>) -> Vec<PathTile> {
    let mut path: Vec<PathTile> = Vec::with_capacity(tiles.len());
    for (index, &tile) in tiles.iter().enumerate() {
        let next = tiles.get(index + 1).and_then(|&next| heading(tile, next));
        let direction = next
            .or(last)
            .or_else(|| path.last().map(|before| before.direction))
            .unwrap_or(PlanDirection::East);
        path.push(PathTile { tile, direction });
    }
    path
}

/// The belts of an L (or straight) drag from `from` to `to`; each points at the next, the last
/// one as the one before it.
pub fn l_path(from: TilePosition, to: TilePosition) -> Vec<PathTile> {
    directed(&l_tiles(from, to), None)
}

/// An end of a drag. On a block's port tile, `inward` is the way into the block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct End {
    pub tile: TilePosition,
    pub inward: Option<PlanDirection>,
}

impl End {
    pub fn free(tile: TilePosition) -> Self {
        Self { tile, inward: None }
    }

    pub fn port(tile: TilePosition, inward: PlanDirection) -> Self {
        Self {
            tile,
            inward: Some(inward),
        }
    }
}

/// The path between two ends. A start on a port has its first belt carry away from the block
/// and the path go on from the tile in front of it; an end on a port has the last belt carry
/// into the block, after a path to the tile in front of that.
pub fn path_between(start: End, end: End) -> Vec<PathTile> {
    let mut from = start.tile;
    let mut tiles = Vec::new();
    if let Some(inward) = start.inward {
        tiles.push(start.tile);
        from = stepped(start.tile, inward.opposite(), 1);
    }
    let mut to = end.tile;
    if let Some(inward) = end.inward {
        to = stepped(end.tile, inward.opposite(), 1);
    }
    for tile in l_tiles(from, to) {
        if !tiles.contains(&tile) {
            tiles.push(tile);
        }
    }
    if end.inward.is_some() && !tiles.contains(&end.tile) {
        tiles.push(end.tile);
    }
    directed(&tiles, end.inward)
}

/// The way into the block of a port tile just outside `bounds`; a corner cell counts as the
/// side it is further out on.
pub fn inward(bounds: TileRect, tile: TilePosition) -> PlanDirection {
    let west = bounds.min.x - tile.x;
    let east = tile.x - (bounds.max.x - 1);
    let north = bounds.min.y - tile.y;
    let south = tile.y - (bounds.max.y - 1);
    let furthest = west.max(east).max(north).max(south);
    if furthest == west {
        PlanDirection::East
    } else if furthest == east {
        PlanDirection::West
    } else if furthest == north {
        PlanDirection::South
    } else {
        PlanDirection::North
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i32, y: i32) -> TilePosition {
        TilePosition::new(x, y)
    }

    fn pairs(path: &[PathTile]) -> Vec<((i32, i32), PlanDirection)> {
        let pair = |belt: &PathTile| ((belt.tile.x, belt.tile.y), belt.direction);
        path.iter().map(pair).collect()
    }

    #[test]
    fn straight_drags_keep_the_direction() {
        use PlanDirection::{East, North, South, West};
        let line = pairs(&l_path(at(0, 0), at(2, 0)));
        assert_eq!(line, [((0, 0), East), ((1, 0), East), ((2, 0), East)]);
        let line = pairs(&l_path(at(0, 0), at(-1, 0)));
        assert_eq!(line, [((0, 0), West), ((-1, 0), West)]);
        let line = pairs(&l_path(at(3, 3), at(3, 5)));
        assert_eq!(line, [((3, 3), South), ((3, 4), South), ((3, 5), South)]);
        let line = pairs(&l_path(at(3, 3), at(3, 2)));
        assert_eq!(line, [((3, 3), North), ((3, 2), North)]);
        let line = pairs(&l_path(at(1, 1), at(1, 1)));
        assert_eq!(line, [((1, 1), East)]);
    }

    /// Dragging into each of the eight quadrants: wider than tall, then taller than wide.
    #[test]
    fn l_paths_of_all_eight_quadrants() {
        use PlanDirection::{East, North, South, West};
        let origin = at(10, 10);
        // (target, first leg direction, corner tile, second leg direction)
        let cases = [
            (at(13, 11), East, (13, 10), South),
            (at(13, 9), East, (13, 10), North),
            (at(7, 11), West, (7, 10), South),
            (at(7, 9), West, (7, 10), North),
            (at(11, 13), South, (10, 13), East),
            (at(9, 13), South, (10, 13), West),
            (at(11, 7), North, (10, 7), East),
            (at(9, 7), North, (10, 7), West),
        ];
        for (to, first, corner, second) in cases {
            let path = l_path(origin, to);
            let tiles = (to.x - origin.x).abs() + (to.y - origin.y).abs() + 1;
            assert_eq!(path.len() as i32, tiles, "{to:?}");
            assert_eq!(path[0].tile, origin);
            assert_eq!(path[0].direction, first, "{to:?}");
            assert_eq!(path.last().map(|belt| belt.tile), Some(to));
            let last = path.last().map(|belt| belt.direction);
            assert_eq!(last, Some(second), "{to:?}");
            let turn = path.iter().find(|belt| belt.direction != first).unwrap();
            assert_eq!((turn.tile.x, turn.tile.y), corner, "{to:?}");
            assert_eq!(turn.direction, second);
            // The corner itself is the first belt of the second leg.
            for pair in path.windows(2) {
                let (x, y) = pair[0].direction.delta();
                assert_eq!(at(pair[0].tile.x + x, pair[0].tile.y + y), pair[1].tile);
            }
        }
    }

    #[test]
    fn a_tie_runs_horizontally_first() {
        let path = l_path(at(0, 0), at(2, 2));
        assert_eq!(path[0].direction, PlanDirection::East);
        assert_eq!(path[2].tile, at(2, 0));
        assert_eq!(path[2].direction, PlanDirection::South);
    }

    #[test]
    fn ports_orient_the_ends() {
        use PlanDirection::{East, South, West};
        // A block on 5..7 by 5..7: a port west of it, one south of it.
        let bounds = TileRect::new(at(5, 5), at(7, 7));
        assert_eq!(inward(bounds, at(4, 6)), East);
        assert_eq!(inward(bounds, at(6, 7)), PlanDirection::North);
        assert_eq!(inward(bounds, at(7, 5)), West);
        assert_eq!(inward(bounds, at(5, 4)), South);

        // Out of the east port at 7,5 to a free tile below and to the right.
        let out = path_between(End::port(at(7, 5), West), End::free(at(9, 8)));
        assert_eq!(pairs(&out)[0], ((7, 5), East));
        assert_eq!(out.last().map(|belt| belt.tile), Some(at(9, 8)));
        // Into the west port at 4,6 from the left.
        let into = path_between(End::free(at(0, 6)), End::port(at(4, 6), East));
        let last = into.last().map(|belt| (belt.tile, belt.direction));
        assert_eq!(last, Some((at(4, 6), East)));
        assert_eq!(into.len(), 5);
    }
}
