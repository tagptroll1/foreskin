//! Panning with the held WASD keys, for the graph canvas and the map views.

use eframe::egui::{InputState, Key, Vec2, vec2};

/// How far WASD moves a view, in screen points per second, at any zoom.
const SPEED: f32 = 800.0;

/// The direction the WASD keys that are `down` ask for; W is up: y -1.
pub fn direction(down: impl Fn(Key) -> bool) -> Vec2 {
    let held = |key| if down(key) { 1.0 } else { 0.0 };
    vec2(held(Key::D) - held(Key::A), held(Key::S) - held(Key::W))
}

/// How far what is shown moves on screen, like a drag, when the view moves by `direction`
/// for `dt` seconds.
pub fn delta(direction: Vec2, dt: f32) -> Vec2 {
    // The view goes one way, what it shows the other.
    -direction * (SPEED * dt)
}

/// Whether a key that pans is down.
pub fn held(input: &InputState) -> bool {
    [Key::W, Key::A, Key::S, Key::D]
        .into_iter()
        .any(|key| input.key_down(key))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::camera::Camera;

    #[test]
    fn key_pan_is_speed_times_dt_at_any_zoom() {
        let delta_up = delta(vec2(0.0, -1.0), 0.01);
        assert_eq!(delta_up, vec2(0.0, 8.0));
        // W moves the view up on the map, at every zoom the same on screen.
        for scale in [0.5, 32.0] {
            let mut camera = Camera::new(foreskin_map::geometry::Position::default());
            camera.scale = scale;
            camera.pan(delta_up);
            assert!((camera.center.y * scale + 8.0).abs() < 1e-9);
        }
        assert_eq!(delta(vec2(1.0, 1.0), 0.5), vec2(-400.0, -400.0));
    }

    #[test]
    fn opposite_keys_cancel() {
        assert_eq!(direction(|key| key == Key::W), vec2(0.0, -1.0));
        assert_eq!(direction(|key| matches!(key, Key::S | Key::D)), vec2(1.0, 1.0));
        assert_eq!(direction(|key| matches!(key, Key::A | Key::D)), Vec2::ZERO);
    }
}
