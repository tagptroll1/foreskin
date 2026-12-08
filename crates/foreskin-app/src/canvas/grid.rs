//! The gridlines and the axis lock lines (`GridManager.Paint`).

use eframe::egui::{Color32, Stroke};
use foreskin_graph::nodes::Point;

use super::paint::Brush;

/// A grid spacing is only drawn as lines when they are further apart than this on screen.
const MIN_SPACING: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridColors {
    pub background: Color32,
    /// Shown instead of minor lines too close to draw.
    pub fill: Color32,
    pub major: Color32,
}

impl GridColors {
    /// Foreman's light theme, or the colors its dark mode sets.
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                background: Color32::from_rgb(23, 23, 23),
                fill: Color32::from_rgb(23, 23, 23),
                major: Color32::from_rgb(124, 124, 124),
            }
        } else {
            Self {
                background: Color32::WHITE,
                fill: Color32::from_rgb(240, 240, 240),
                major: Color32::from_rgb(200, 200, 200),
            }
        }
    }
}

/// The multiples of `unit` from the one at or next to `start` up to `start + length`.
pub fn lines(start: i32, length: i32, unit: i32) -> impl Iterator<Item = i32> {
    let first = start - start % unit;
    (first..start.saturating_add(length)).step_by(unit.max(1) as usize)
}

/// Whether lines `unit` apart are drawn one by one.
fn drawn(width: i32, scale: f32, unit: i32) -> bool {
    width > unit && scale * unit as f32 > MIN_SPACING
}

fn cross(brush: &Brush, at: Point, stroke: Stroke) {
    vertical(brush, at.x, stroke);
    horizontal(brush, at.y, stroke);
}

fn vertical(brush: &Brush, x: i32, stroke: Stroke) {
    let x = brush.view.graph_to_screen(x as f32, 0.0).x;
    brush.painter.vline(x, brush.view.rect.y_range(), stroke);
}

fn horizontal(brush: &Brush, y: i32, stroke: Stroke) {
    let y = brush.view.graph_to_screen(0.0, y as f32).y;
    brush.painter.hline(brush.view.rect.x_range(), y, stroke);
}

fn draw_lines(brush: &Brush, unit: i32, color: Color32) {
    let visible = brush.view.visible_bounds();
    let stroke = Stroke::new(1.0, color);
    for x in lines(visible.x, visible.width, unit) {
        vertical(brush, x, stroke);
    }
    for y in lines(visible.y, visible.height, unit) {
        horizontal(brush, y, stroke);
    }
}

pub fn draw(brush: &Brush, minor: i32, major: i32, colors: GridColors) {
    let width = brush.view.visible_bounds().width;
    let scale = brush.view.scale;
    if minor > 0 {
        if drawn(width, scale, minor) {
            draw_lines(brush, minor, Color32::from_rgb(230, 230, 230));
        } else {
            brush.painter.rect_filled(brush.view.rect, 0.0, colors.fill);
        }
    }
    if major > minor && drawn(width, scale, major) {
        draw_lines(brush, major, colors.major);
    }
}

pub fn draw_locked_axis(brush: &Brush, at: Point) {
    cross(brush, at, Stroke::new(3.0, Color32::from_rgb(180, 80, 80)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_multiples_of_the_unit() {
        assert_eq!(lines(-20, 40, 12).collect::<Vec<_>>(), [-12, 0, 12]);
        assert_eq!(lines(20, 20, 12).collect::<Vec<_>>(), [12, 24, 36]);
    }

    #[test]
    fn close_lines_are_not_drawn() {
        assert!(drawn(800, 1.0, 12));
        assert!(!drawn(800, 0.5, 12));
        assert!(!drawn(10, 1.0, 12));
    }
}
