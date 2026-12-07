//! Snapping to the grid (`GridManager.AlignToGrid`).

use crate::nodes::Point;

/// The minor grid; the default does not snap.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Grid {
    pub unit: i32,
    pub show: bool,
}

impl Grid {
    pub fn align(&self, value: i32) -> i32 {
        if self.unit < 1 || !self.show {
            return value;
        }
        let value = value.wrapping_add(value.signum().wrapping_mul(self.unit) / 2);
        value - value % self.unit
    }

    pub fn align_point(&self, point: Point) -> Point {
        Point::new(self.align(point.x), self.align(point.y))
    }
}
