//! Panning with a middle drag or the WASD keys, and zooming with the wheel.

use eframe::egui::{self, Event, Key, MouseWheelUnit, PointerButton, Rect, Vec2, vec2};

use super::camera::Camera;

/// Points of scrolling are turned into a zoom factor `exp(points * SCROLL_ZOOM)`.
const SCROLL_ZOOM: f64 = 0.004;
/// Points a line and a page of scrolling stand for.
const LINE_POINTS: f32 = 50.0;
const PAGE_POINTS: f32 = 400.0;

/// By how much a wheel turn or a pinch scales the map.
fn zoom_factor(event: &Event) -> Option<f64> {
    match *event {
        Event::MouseWheel { unit, delta, .. } => {
            let points = match unit {
                MouseWheelUnit::Point => delta.y,
                MouseWheelUnit::Line => delta.y * LINE_POINTS,
                MouseWheelUnit::Page => delta.y * PAGE_POINTS,
            };
            Some((f64::from(points) * SCROLL_ZOOM).exp())
        }
        Event::Zoom(factor) => Some(f64::from(factor)),
        _ => None,
    }
}

/// How far WASD moves the view, in screen points per second, at any zoom.
const KEY_PAN_SPEED: f32 = 800.0;

/// The drag-like delta for `camera.pan` when the view moves by `direction` (W is up: y -1)
/// for `dt` seconds.
fn key_pan_delta(direction: Vec2, dt: f32) -> Vec2 {
    // Panning moves the world with the delta, so the view goes the other way.
    -direction * (KEY_PAN_SPEED * dt)
}

/// The direction the held WASD keys ask for; none with a modifier held.
fn key_direction(i: &egui::InputState) -> Vec2 {
    if !i.modifiers.is_none() {
        return Vec2::ZERO;
    }
    let held = |key| if i.key_down(key) { 1.0 } else { 0.0 };
    vec2(held(Key::D) - held(Key::A), held(Key::S) - held(Key::W))
}

/// `keys` is off while something else takes the keyboard.
pub fn apply(ui: &egui::Ui, response: &egui::Response, area: Rect, camera: &mut Camera, min_scale: f64, keys: bool) {
    if response.dragged_by(PointerButton::Middle) {
        camera.pan(response.drag_delta());
    }
    if keys && ui.memory(|m| m.focused().is_none()) {
        let (direction, dt) = ui.input(|i| (key_direction(i), i.stable_dt));
        if direction != Vec2::ZERO {
            camera.pan(key_pan_delta(direction, dt));
            // Held keys send no events of their own.
            ui.ctx().request_repaint();
        }
    }
    let Some(cursor) = response.hover_pos() else {
        return;
    };
    let factor: f64 = ui.input(|i| i.events.iter().filter_map(zoom_factor).product());
    if factor != 1.0 {
        camera.zoom(area, cursor, factor, min_scale);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_and_pinch_zoom() {
        assert_eq!(zoom_factor(&Event::Zoom(2.0)), Some(2.0));
        assert_eq!(zoom_factor(&Event::PointerGone), None);
    }

    #[test]
    fn key_pan_is_speed_times_dt_at_any_zoom() {
        let delta = key_pan_delta(vec2(0.0, -1.0), 0.01);
        assert_eq!(delta, vec2(0.0, 8.0));
        // W moves the view up on the map, at every zoom the same on screen.
        for scale in [0.5, 32.0] {
            let mut camera = Camera::new(foreskin_map::geometry::Position::default());
            camera.scale = scale;
            camera.pan(delta);
            assert!((camera.center.y * scale + 8.0).abs() < 1e-9);
        }
        let diagonal = key_pan_delta(vec2(1.0, 1.0), 0.5);
        assert_eq!(diagonal, vec2(-400.0, -400.0));
    }
}
