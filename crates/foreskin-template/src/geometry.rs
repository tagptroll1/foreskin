//! Rectangles in tile units, and the copies of a repeating template.

use foreskin_map::plan::PlannedEntity;

use crate::model::{Axis, Repeat};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl Rect {
    /// The footprint of `entity` moved by `(dx, dy)` tiles.
    pub fn of(entity: &PlannedEntity, dx: i32, dy: i32) -> Self {
        let world = entity.footprint().world();
        let (dx, dy) = (f64::from(dx), f64::from(dy));
        Self {
            min_x: world.min.x + dx,
            min_y: world.min.y + dy,
            max_x: world.max.x + dx,
            max_y: world.max.y + dy,
        }
    }

    /// Grown by `distance` on every side.
    pub fn grown(self, distance: f64) -> Self {
        Self {
            min_x: self.min_x - distance,
            min_y: self.min_y - distance,
            max_x: self.max_x + distance,
            max_y: self.max_y + distance,
        }
    }

    pub fn center(self) -> (f64, f64) {
        ((self.min_x + self.max_x) / 2.0, (self.min_y + self.max_y) / 2.0)
    }

    /// The square of half side `half` around the centre: what a pole supplies.
    pub fn supply_square(self, half: f64) -> Self {
        let (x, y) = self.center();
        Self {
            min_x: x - half,
            min_y: y - half,
            max_x: x + half,
            max_y: y + half,
        }
    }

    /// Whether the overlap has positive area; touching edges do not count.
    pub fn overlaps(self, other: Self) -> bool {
        self.min_x < other.max_x && other.min_x < self.max_x && self.min_y < other.max_y && other.min_y < self.max_y
    }
}

/// The tile offset of copy `k`.
pub fn offset(repeat: Repeat, k: i32) -> (i32, i32) {
    let step = i32::try_from(repeat.period).unwrap_or(i32::MAX).saturating_mul(k);
    match repeat.axis {
        Axis::Horizontal => (step, 0),
        Axis::Vertical => (0, step),
    }
}
