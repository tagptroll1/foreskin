//! Which part of a surface a rectangle of the world covers.

use crate::geometry::{CHUNK_SIZE, ChunkPosition, Position};
use crate::snapshot::{Chunk, Surface};

/// A rectangle in tiles, `min` north west of `max`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldRect {
    pub min: Position,
    pub max: Position,
}

impl WorldRect {
    pub fn new(min: Position, max: Position) -> Self {
        Self { min, max }
    }

    pub fn expanded(self, by: f64) -> Self {
        Self {
            min: Position::new(self.min.x - by, self.min.y - by),
            max: Position::new(self.max.x + by, self.max.y + by),
        }
    }

    /// The north and west edges are inside, the south and east ones are not.
    pub fn contains(self, point: Position) -> bool {
        point.x >= self.min.x && point.x < self.max.x && point.y >= self.min.y && point.y < self.max.y
    }

    /// Touching edges do not count.
    pub fn intersects(self, other: Self) -> bool {
        self.min.x < other.max.x && other.min.x < self.max.x && self.min.y < other.max.y && other.min.y < self.max.y
    }

    /// The first and last chunk, both included, with a part inside this rectangle.
    pub fn chunk_range(self) -> (ChunkPosition, ChunkPosition) {
        let size = f64::from(CHUNK_SIZE);
        let first = |at: f64| (at / size).floor() as i32;
        // An edge on a chunk border does not reach into the next chunk.
        let last = |at: f64| (at / size).ceil() as i32 - 1;
        (
            ChunkPosition::new(first(self.min.x), first(self.min.y)),
            ChunkPosition::new(last(self.max.x), last(self.max.y)),
        )
    }
}

/// First and last chunk, both included.
pub type ChunkRange = (ChunkPosition, ChunkPosition);

/// The range to hold when `needed` is not fully inside `held`: `needed` grown by `margin` chunks
/// on every side, so that small pans do not ask again. `None` while `held` still covers it.
pub fn regrown_range(held: Option<ChunkRange>, needed: ChunkRange, margin: i32) -> Option<ChunkRange> {
    let inside = held.is_some_and(|(first, last)| {
        first.x <= needed.0.x && first.y <= needed.0.y && needed.1.x <= last.x && needed.1.y <= last.y
    });
    (!inside).then(|| {
        (
            ChunkPosition::new(needed.0.x - margin, needed.0.y - margin),
            ChunkPosition::new(needed.1.x + margin, needed.1.y + margin),
        )
    })
}

/// The tiles of a chunk.
pub fn chunk_rect(position: ChunkPosition) -> WorldRect {
    let size = f64::from(CHUNK_SIZE);
    let min = Position::new(f64::from(position.x) * size, f64::from(position.y) * size);
    WorldRect::new(min, Position::new(min.x + size, min.y + size))
}

/// The charted chunks with a part inside the rectangle, north to south, then west to east.
pub fn visible_chunks(surface: &Surface, rect: WorldRect) -> impl Iterator<Item = &Chunk> {
    let (first, last) = rect.chunk_range();
    surface.chunks_between(first, last)
}

/// The rectangle around everything charted. `None` for a surface without chunks.
pub fn surface_bounds(surface: &Surface) -> Option<WorldRect> {
    let mut chunks = surface.chunks.iter().map(|chunk| chunk_rect(chunk.position));
    let first = chunks.next()?;
    Some(chunks.fold(first, |all, chunk| WorldRect {
        min: Position::new(all.min.x.min(chunk.min.x), all.min.y.min(chunk.min.y)),
        max: Position::new(all.max.x.max(chunk.max.x), all.max.y.max(chunk.max.y)),
    }))
}

/// Where a surface is first looked at: the origin if it is charted, else the first chunk.
pub fn start_position(surface: &Surface) -> Position {
    let origin = ChunkPosition::new(0, 0);
    match surface.chunks.first() {
        Some(first) if surface.chunk(origin).is_none() => {
            let rect = chunk_rect(first.position);
            Position::new((rect.min.x + rect.max.x) / 2.0, (rect.min.y + rect.max.y) / 2.0)
        }
        _ => Position::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::surface_with_chunks;
    use super::*;

    fn rect(min: (f64, f64), max: (f64, f64)) -> WorldRect {
        WorldRect::new(Position::new(min.0, min.1), Position::new(max.0, max.1))
    }

    fn visible(surface: &Surface, view: WorldRect) -> Vec<(i32, i32)> {
        visible_chunks(surface, view)
            .map(|chunk| (chunk.position.x, chunk.position.y))
            .collect()
    }

    #[test]
    fn only_charted_chunks_touching_the_view() {
        let surface = surface_with_chunks(&[(-1, -1), (0, -1), (0, 0), (1, 0), (2, 0), (0, 1), (5, 5)]);
        // Inside one chunk.
        assert_eq!(visible(&surface, rect((1.0, 1.0), (31.0, 31.0))), [(0, 0)]);
        // Edges on chunk borders do not take in the neighbours.
        assert_eq!(visible(&surface, rect((0.0, 0.0), (32.0, 32.0))), [(0, 0)]);
        // A sliver over a border does, also at negative coordinates.
        assert_eq!(
            visible(&surface, rect((-0.5, -0.5), (32.5, 32.5))),
            [(-1, -1), (0, -1), (0, 0), (1, 0), (0, 1)]
        );
        assert!(visible(&surface, rect((64.0, 64.0), (96.0, 96.0))).is_empty());
    }

    #[test]
    fn the_held_range_is_regrown_only_when_left() {
        let range = |a: (i32, i32), b: (i32, i32)| (ChunkPosition::new(a.0, a.1), ChunkPosition::new(b.0, b.1));
        let needed = range((0, 0), (3, 3));
        let held = regrown_range(None, needed, 2).unwrap();
        assert_eq!(held, range((-2, -2), (5, 5)));
        // Panning two chunks either way stays inside.
        assert_eq!(regrown_range(Some(held), range((2, 2), (5, 5)), 2), None);
        assert_eq!(regrown_range(Some(held), range((-2, -2), (1, 1)), 2), None);
        // One more chunk leaves it.
        let past = range((3, 0), (6, 3));
        assert_eq!(regrown_range(Some(held), past, 2), Some(range((1, -2), (8, 5))));
    }

    #[test]
    fn bounds_and_start() {
        let charted = surface_with_chunks(&[(-1, -1), (0, 0), (2, 1)]);
        assert_eq!(surface_bounds(&charted), Some(rect((-32.0, -32.0), (96.0, 64.0))));
        assert_eq!(start_position(&charted), Position::default());

        let away = surface_with_chunks(&[(3, -2), (4, -2)]);
        assert_eq!(start_position(&away), Position::new(112.0, -48.0));
        assert_eq!(surface_bounds(&surface_with_chunks(&[])), None);
    }
}
