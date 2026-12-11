//! Panning with a middle or right drag, as on the graph canvas, and zooming with the wheel.

use eframe::egui::{self, Event, MouseWheelUnit, PointerButton, Rect};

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

pub fn apply(ui: &egui::Ui, response: &egui::Response, area: Rect, camera: &mut Camera, min_scale: f64) {
    if response.dragged_by(PointerButton::Middle) || response.dragged_by(PointerButton::Secondary) {
        camera.pan(response.drag_delta());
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
}
