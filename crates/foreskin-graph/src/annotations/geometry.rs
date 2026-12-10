//! Hit testing, resize handles and resizing (`AnnotationElement`). An annotation's `x`, `y`
//! is its centre.

use crate::graph::Bounds;
use crate::nodes::Point;
use crate::save::Annotation;

/// The clickable border of an unselected shape, in screen pixels.
const EDGE_HIT_PIXELS: f32 = 8.0;
/// Half the size of a handle as drawn and as clicked, in screen pixels.
const HANDLE_DRAW_PIXELS: f32 = 5.0;
const HANDLE_HIT_PIXELS: f32 = 10.0;
/// The smallest width or height a resize gives, in graph units.
pub const MIN_SIZE: i32 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    TopLeft,
    TopCenter,
    TopRight,
    MiddleLeft,
    MiddleRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl Handle {
    pub const ALL: [Self; 8] = [
        Self::TopLeft,
        Self::TopCenter,
        Self::TopRight,
        Self::MiddleLeft,
        Self::MiddleRight,
        Self::BottomLeft,
        Self::BottomCenter,
        Self::BottomRight,
    ];

    fn moves_left(self) -> bool {
        matches!(self, Self::TopLeft | Self::MiddleLeft | Self::BottomLeft)
    }

    fn moves_right(self) -> bool {
        matches!(self, Self::TopRight | Self::MiddleRight | Self::BottomRight)
    }

    fn moves_top(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopCenter | Self::TopRight)
    }

    fn moves_bottom(self) -> bool {
        matches!(self, Self::BottomLeft | Self::BottomCenter | Self::BottomRight)
    }
}

/// `Rectangle.Contains`: the right and bottom edges are outside.
fn holds(area: Bounds, point: Point) -> bool {
    point.x >= area.x
        && point.x < area.x.wrapping_add(area.width)
        && point.y >= area.y
        && point.y < area.y.wrapping_add(area.height)
}

/// A resize drag of `handle`, from the annotation as it was when pressed.
#[derive(Debug, Clone, Copy)]
pub struct Resize<'a> {
    pub start: &'a Annotation,
    pub handle: Handle,
}

impl Resize<'_> {
    /// The annotation with the handle moved by `dx`, `dy`. Text grows or shrinks its font
    /// with the box.
    pub fn apply(self, dx: i32, dy: i32) -> Annotation {
        let (x, y) = self.start.center();
        let (width, height) = self.start.size();
        let mut left = x - width / 2;
        let mut right = x + width / 2;
        let mut top = y - height / 2;
        let mut bottom = y + height / 2;
        let handle = self.handle;
        if handle.moves_left() {
            left += dx;
        }
        if handle.moves_right() {
            right += dx;
        }
        if handle.moves_top() {
            top += dy;
        }
        if handle.moves_bottom() {
            bottom += dy;
        }
        if right - left < MIN_SIZE {
            if handle.moves_left() {
                left = right - MIN_SIZE;
            } else {
                right = left + MIN_SIZE;
            }
        }
        if bottom - top < MIN_SIZE {
            if handle.moves_top() {
                top = bottom - MIN_SIZE;
            } else {
                bottom = top + MIN_SIZE;
            }
        }

        let mut resized = self.start.clone();
        let (new_width, new_height) = (right - left, bottom - top);
        resized.set_size(new_width, new_height);
        resized.set_center(left + new_width / 2, top + new_height / 2);
        if let Annotation::Text(text) = &mut resized {
            let size = super::compute_resize_font_size(text.font_size, width, height, new_width, new_height);
            super::set_font_size(text, size);
        }
        resized
    }
}

impl Annotation {
    pub fn center(&self) -> (i32, i32) {
        match self {
            Self::Text(a) => (a.x, a.y),
            Self::Shape(a) => (a.x, a.y),
        }
    }

    pub fn size(&self) -> (i32, i32) {
        match self {
            Self::Text(a) => (a.width, a.height),
            Self::Shape(a) => (a.width, a.height),
        }
    }

    pub fn set_center(&mut self, new_x: i32, new_y: i32) {
        let (x, y) = match self {
            Self::Text(a) => (&mut a.x, &mut a.y),
            Self::Shape(a) => (&mut a.x, &mut a.y),
        };
        (*x, *y) = (new_x, new_y);
    }

    pub fn set_size(&mut self, new_width: i32, new_height: i32) {
        let (width, height) = match self {
            Self::Text(a) => (&mut a.width, &mut a.height),
            Self::Shape(a) => (&mut a.width, &mut a.height),
        };
        (*width, *height) = (new_width, new_height);
    }

    pub fn translate(&mut self, dx: i32, dy: i32) {
        let (x, y) = self.center();
        self.set_center(x.wrapping_add(dx), y.wrapping_add(dy));
    }

    /// The area covered, in graph units.
    pub fn bounds(&self) -> Bounds {
        let (x, y) = self.center();
        let (width, height) = self.size();
        Bounds {
            x: x.wrapping_sub(width / 2),
            y: y.wrapping_sub(height / 2),
            width,
            height,
        }
    }

    /// Half the size of a handle: `pixels` on screen, but not large next to a small box.
    fn handle_half(&self, pixels: f32, scale: f32, divisor: f32, floor: f32) -> i32 {
        let (width, height) = self.size();
        let cap = width.min(height) as f32 / divisor;
        (floor - 1.0).max((pixels / scale).min(cap.max(floor))) as i32
    }

    /// The square of `handle` as drawn at the view `scale`.
    pub fn handle_rect(&self, handle: Handle, scale: f32) -> Bounds {
        self.handle_square(handle, self.handle_half(HANDLE_DRAW_PIXELS, scale, 5.0, 4.0))
    }

    fn handle_square(&self, handle: Handle, half: i32) -> Bounds {
        let (x, y) = self.center();
        let (width, height) = self.size();
        let column = if handle.moves_left() {
            x - width / 2
        } else if handle.moves_right() {
            x + width / 2
        } else {
            x
        };
        let row = if handle.moves_top() {
            y - height / 2
        } else if handle.moves_bottom() {
            y + height / 2
        } else {
            y
        };
        Bounds {
            x: column - half,
            y: row - half,
            width: half * 2,
            height: half * 2,
        }
    }

    /// The resize handle at `point`; only a selected annotation has them.
    pub fn handle_at(&self, point: Point, scale: f32) -> Option<Handle> {
        let half = self.handle_half(HANDLE_HIT_PIXELS, scale, 4.0, 6.0);
        Handle::ALL
            .into_iter()
            .find(|&handle| holds(self.handle_square(handle, half), point))
    }

    /// Whether a click at `point` picks it: the box, and the handles when selected.
    pub fn pick(&self, point: Point, selected: bool, scale: f32) -> bool {
        selected && self.handle_at(point, scale).is_some() || holds(self.bounds(), point)
    }

    /// `ContainsPoint`, which the move cursor follows: an unselected shape is hollow.
    pub fn grabs(&self, point: Point, selected: bool, scale: f32) -> bool {
        if selected || matches!(self, Self::Text(_)) {
            return self.pick(point, selected, scale);
        }
        if !holds(self.bounds(), point) {
            return false;
        }
        let (x, y) = self.center();
        let (width, height) = self.size();
        let edge = EDGE_HIT_PIXELS / scale;
        let (local_x, local_y) = ((point.x - x) as f32, (point.y - y) as f32);
        let (half_width, half_height) = ((width / 2) as f32, (height / 2) as f32);
        local_x <= -half_width + edge
            || local_x >= half_width - edge
            || local_y <= -half_height + edge
            || local_y >= half_height - edge
    }

    /// Whether the selection box takes it: overlapping, but not drawn entirely inside.
    pub fn lasso_intersects_edge(&self, lasso: Bounds) -> bool {
        let (x, y) = self.center();
        let (width, height) = self.size();
        let (left, right) = (x - width / 2, x + width / 2);
        let (top, bottom) = (y - height / 2, y + height / 2);
        let (lasso_right, lasso_bottom) = (lasso.x + lasso.width, lasso.y + lasso.height);
        let overlaps = lasso_right > left && lasso.x < right && lasso_bottom > top && lasso.y < bottom;
        let inside = lasso.x >= left && lasso_right <= right && lasso.y >= top && lasso_bottom <= bottom;
        overlaps && !inside
    }
}
