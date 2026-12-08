//! Screen and graph coordinates (`ProductionGraphViewer.{ScreenToGraph, GraphToScreen,
//! UpdateGraphBounds}` and the zoom of its mouse wheel handler).

use eframe::egui::{Pos2, Rect, pos2};
use foreskin_graph::graph::Bounds;
use foreskin_graph::nodes::Point;

pub const MIN_SCALE: f32 = 0.01;
pub const MAX_SCALE: f32 = 2.0;
const ZOOM_STEP: f32 = 1.1;

/// The part of the graph the canvas shows: graph `-offset` is in the middle of `rect`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub offset: Point,
    pub scale: f32,
    pub rect: Rect,
}

impl Viewport {
    pub fn new(offset: Point, scale: f32, rect: Rect) -> Self {
        // A file may hold a scale that cannot be divided by.
        let scale = if scale > 0.0 { scale } else { 1.0 };
        Self { offset, scale, rect }
    }

    /// The middle of the canvas, at a whole pixel as in C#.
    fn middle(&self) -> Pos2 {
        pos2(
            self.rect.min.x + (self.rect.width() / 2.0).floor(),
            self.rect.min.y + (self.rect.height() / 2.0).floor(),
        )
    }

    pub fn screen_to_graph(&self, screen: Pos2) -> Point {
        let middle = self.middle();
        let x = (screen.x - middle.x) / self.scale - self.offset.x as f32;
        let y = (screen.y - middle.y) / self.scale - self.offset.y as f32;
        Point::new(x.round_ties_even() as i32, y.round_ties_even() as i32)
    }

    pub fn graph_to_screen(&self, x: f32, y: f32) -> Pos2 {
        let middle = self.middle();
        pos2(
            (x + self.offset.x as f32) * self.scale + middle.x,
            (y + self.offset.y as f32) * self.scale + middle.y,
        )
    }

    pub fn pan(&mut self, x: i32, y: i32) {
        self.offset = Point::new(self.offset.x.wrapping_add(x), self.offset.y.wrapping_add(y));
    }

    /// One step of the mouse wheel, keeping the graph point under `screen` in place.
    pub fn zoom(&mut self, screen: Pos2, zoom_in: bool) {
        let old = self.screen_to_graph(screen);
        let scale = if zoom_in {
            self.scale * ZOOM_STEP
        } else {
            self.scale / ZOOM_STEP
        };
        self.scale = scale.clamp(MIN_SCALE, MAX_SCALE);
        let new = self.screen_to_graph(screen);
        self.pan(new.x.wrapping_sub(old.x), new.y.wrapping_sub(old.y));
    }

    /// Keeps the middle of the view inside the graph's bounds; an empty graph is centred.
    pub fn limit(&mut self, bounds: Bounds) {
        if bounds.width == 0 || bounds.height == 0 {
            self.offset = Point::default();
            return;
        }
        let centre = self.screen_to_graph(self.middle());
        let right = bounds.x.wrapping_add(bounds.width);
        let bottom = bounds.y.wrapping_add(bounds.height);
        let x = centre.x.clamp(bounds.x, right.max(bounds.x));
        let y = centre.y.clamp(bounds.y, bottom.max(bounds.y));
        self.pan(centre.x.wrapping_sub(x), centre.y.wrapping_sub(y));
    }

    /// The graph area on screen.
    pub fn visible_bounds(&self) -> Bounds {
        let (width, height) = (self.rect.width(), self.rect.height());
        Bounds {
            x: (-width / (2.0 * self.scale) - self.offset.x as f32) as i32,
            y: (-height / (2.0 * self.scale) - self.offset.y as f32) as i32,
            width: (width / self.scale) as i32,
            height: (height / self.scale) as i32,
        }
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::vec2;

    use super::*;

    fn view(offset: Point, scale: f32) -> Viewport {
        Viewport::new(offset, scale, Rect::from_min_size(pos2(0.0, 100.0), vec2(800.0, 600.0)))
    }

    #[test]
    fn transforms_are_inverse() {
        let view = view(Point::new(10, -20), 2.0);
        assert_eq!(view.screen_to_graph(pos2(400.0, 400.0)), Point::new(-10, 20));
        assert_eq!(view.screen_to_graph(pos2(500.0, 300.0)), Point::new(40, -30));
        assert_eq!(view.graph_to_screen(40.0, -30.0), pos2(500.0, 300.0));
    }

    #[test]
    fn zoom_keeps_the_point_under_the_cursor() {
        let mut view = view(Point::new(0, 0), 1.0);
        let cursor = pos2(730.0, 180.0);
        let before = view.screen_to_graph(cursor);
        view.zoom(cursor, true);
        assert_eq!(view.scale, 1.1);
        let after = view.screen_to_graph(cursor);
        assert!((after.x - before.x).abs() <= 1 && (after.y - before.y).abs() <= 1);
        view.zoom(cursor, false);
        assert!((view.scale - 1.0).abs() < 1e-6);
    }

    #[test]
    fn zoom_is_limited() {
        let mut view = view(Point::default(), 1.0);
        for _ in 0..100 {
            view.zoom(pos2(400.0, 400.0), true);
        }
        assert_eq!(view.scale, MAX_SCALE);
        for _ in 0..100 {
            view.zoom(pos2(400.0, 400.0), false);
        }
        assert_eq!(view.scale, MIN_SCALE);
    }

    #[test]
    fn view_stays_in_the_graph_bounds() {
        let bounds = Bounds {
            x: -200,
            y: -200,
            width: 400,
            height: 400,
        };
        let mut limited = view(Point::new(-1000, 500), 1.0);
        limited.limit(bounds);
        assert_eq!(limited.offset, Point::new(-200, 200));
        limited.limit(Bounds::default());
        assert_eq!(limited.offset, Point::default());
    }

    #[test]
    fn visible_bounds_follow_scale_and_offset() {
        let bounds = view(Point::new(100, 0), 2.0).visible_bounds();
        assert_eq!(
            (bounds.x, bounds.y, bounds.width, bounds.height),
            (-300, -150, 400, 300)
        );
    }
}
