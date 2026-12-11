//! Where a surface is looked at from. World units are tiles, `y` grows south; screen units are
//! egui points.

use eframe::egui::{Pos2, Rect, Vec2, pos2};
use foreskin_map::geometry::Position;
use foreskin_map::view::WorldRect;

/// Points per tile, zoomed all the way in.
pub const MAX_SCALE: f64 = 128.0;
/// From this many points per tile on, entities are drawn with sprites.
pub const DETAIL_SCALE: f64 = 8.0;
/// Points per tile a surface is first shown at.
const START_SCALE: f64 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// The tile position in the middle of the view.
    pub center: Position,
    /// Points per tile.
    pub scale: f64,
}

impl Camera {
    pub fn new(center: Position) -> Self {
        Self {
            center,
            scale: START_SCALE,
        }
    }

    pub fn to_screen(self, area: Rect, world: Position) -> Pos2 {
        let middle = area.center();
        pos2(
            middle.x + ((world.x - self.center.x) * self.scale) as f32,
            middle.y + ((world.y - self.center.y) * self.scale) as f32,
        )
    }

    pub fn to_world(self, area: Rect, screen: Pos2) -> Position {
        let offset = screen - area.center();
        Position::new(
            self.center.x + f64::from(offset.x) / self.scale,
            self.center.y + f64::from(offset.y) / self.scale,
        )
    }

    pub fn screen_rect(self, area: Rect, world: WorldRect) -> Rect {
        Rect::from_min_max(self.to_screen(area, world.min), self.to_screen(area, world.max))
    }

    /// The part of the world shown in `area`.
    pub fn visible(self, area: Rect) -> WorldRect {
        WorldRect::new(self.to_world(area, area.min), self.to_world(area, area.max))
    }

    /// Moves the world along with a drag of `delta` points.
    pub fn pan(&mut self, delta: Vec2) {
        self.center.x -= f64::from(delta.x) / self.scale;
        self.center.y -= f64::from(delta.y) / self.scale;
    }

    /// Scales by `factor`, keeping what is under `cursor` there.
    pub fn zoom(&mut self, area: Rect, cursor: Pos2, factor: f64, min_scale: f64) {
        let held = self.to_world(area, cursor);
        self.scale = (self.scale * factor).clamp(min_scale.min(MAX_SCALE), MAX_SCALE);
        let moved = self.to_world(area, cursor);
        self.center.x += held.x - moved.x;
        self.center.y += held.y - moved.y;
    }
}

/// The smallest scale: a whole surface fits in the view twice over.
pub fn min_scale(area: Rect, bounds: Option<WorldRect>) -> f64 {
    let fits = bounds.map(|bounds| {
        let across = f64::from(area.width()) / (bounds.max.x - bounds.min.x).max(1.0);
        let down = f64::from(area.height()) / (bounds.max.y - bounds.min.y).max(1.0);
        across.min(down) / 2.0
    });
    fits.unwrap_or(1.0).clamp(0.001, 1.0)
}

#[cfg(test)]
mod tests {
    use eframe::egui::vec2;

    use super::*;

    fn area() -> Rect {
        Rect::from_min_size(pos2(100.0, 50.0), vec2(800.0, 600.0))
    }

    #[test]
    fn screen_and_world_agree() {
        let camera = Camera::new(Position::new(10.0, -20.0));
        assert_eq!(camera.to_screen(area(), camera.center), area().center());
        let (tile, point) = (Position::new(11.0, -19.0), pos2(516.0, 366.0));
        assert_eq!(camera.to_screen(area(), tile), point);
        assert_eq!(camera.to_world(area(), point), tile);
        let seen = camera.visible(area());
        assert_eq!(seen.min, Position::new(-15.0, -38.75));
        assert_eq!(seen.max, Position::new(35.0, -1.25));
    }

    #[test]
    fn pans_with_the_drag_and_zooms_around_the_cursor() {
        let mut camera = Camera::new(Position::default());
        camera.pan(vec2(32.0, -16.0));
        assert_eq!(camera.center, Position::new(-2.0, 1.0));

        let cursor = pos2(200.0, 100.0);
        let held = camera.to_world(area(), cursor);
        camera.zoom(area(), cursor, 2.0, 0.5);
        assert_eq!(camera.scale, 32.0);
        assert_eq!(camera.to_world(area(), cursor), held);
        camera.zoom(area(), cursor, 1000.0, 0.5);
        assert_eq!(camera.scale, MAX_SCALE);
        camera.zoom(area(), cursor, 1e-6, 0.5);
        assert_eq!(camera.scale, 0.5);
    }

    #[test]
    fn a_whole_surface_fits() {
        let bounds = WorldRect::new(Position::new(0.0, 0.0), Position::new(8000.0, 1000.0));
        assert_eq!(min_scale(area(), Some(bounds)), 0.05);
        assert_eq!(min_scale(area(), None), 1.0);
    }
}
