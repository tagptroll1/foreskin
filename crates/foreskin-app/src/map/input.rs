//! Panning with a middle drag or the WASD keys, and zooming with the wheel.

use eframe::egui::{self, Event, MouseWheelUnit, PointerButton, Rect, Vec2};

use super::camera::Camera;
use crate::key_pan;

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

/// The direction the held WASD keys ask for; none with a modifier held.
fn key_direction(i: &egui::InputState) -> Vec2 {
    if !i.modifiers.is_none() {
        return Vec2::ZERO;
    }
    key_pan::direction(|key| i.key_down(key))
}

/// `keys` is off while something else takes the keyboard.
pub fn apply(ui: &egui::Ui, response: &egui::Response, area: Rect, camera: &mut Camera, min_scale: f64, keys: bool) {
    if response.dragged_by(PointerButton::Middle) {
        camera.pan(response.drag_delta());
    }
    if keys && ui.memory(|m| m.focused().is_none()) {
        let (direction, dt) = ui.input(|i| (key_direction(i), i.stable_dt));
        if direction != Vec2::ZERO {
            camera.pan(key_pan::delta(direction, dt));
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

    /// How far one second of held W moves the map's centre, in screen points.
    fn pan_with_w(modifiers: egui::Modifiers) -> f64 {
        let ctx = egui::Context::default();
        let area = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let mut camera = Camera::new(foreskin_map::geometry::Position::default());
        camera.scale = 4.0;
        for frame in 0..=10 {
            let w = Event::Key {
                key: egui::Key::W,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            };
            let input = egui::RawInput {
                screen_rect: Some(area),
                time: Some(f64::from(frame) * 0.1),
                predicted_dt: 0.1,
                events: if frame == 1 {
                    vec![Event::ModifiersChanged(modifiers), w]
                } else {
                    vec![]
                },
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let response = ui.allocate_rect(area, egui::Sense::click_and_drag());
                apply(ui, &response, area, &mut camera, 0.1, true);
            });
            output.textures_delta.clear();
        }
        camera.center.y * camera.scale
    }

    #[test]
    fn held_keys_pan_at_800_points_a_second_without_modifiers() {
        assert!((pan_with_w(egui::Modifiers::NONE) + 800.0).abs() < 0.01);
        for modifiers in [egui::Modifiers::SHIFT, egui::Modifiers::ALT, egui::Modifiers::COMMAND] {
            assert_eq!(pan_with_w(modifiers), 0.0);
        }
    }
}
