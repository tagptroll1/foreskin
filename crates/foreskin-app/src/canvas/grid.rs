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
    pub minor: Color32,
    pub major: Color32,
}

impl GridColors {
    /// Foreman's light theme, or the colors its dark mode sets.
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                background: Color32::from_rgb(23, 23, 23),
                // About as bright as the minor lines and gaps average out to.
                fill: Color32::from_rgb(28, 28, 28),
                minor: Color32::from_rgb(40, 40, 40),
                major: Color32::from_rgb(65, 65, 65),
            }
        } else {
            Self {
                background: Color32::WHITE,
                fill: Color32::from_rgb(240, 240, 240),
                minor: Color32::from_rgb(230, 230, 230),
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
            draw_lines(brush, minor, colors.minor);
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
    use eframe::egui::{self, Rect, Shape, pos2, vec2};

    use super::*;
    use crate::canvas::transform::Viewport;

    /// The colors of the lines and fills `draw` paints at `scale`.
    fn painted(scale: f32, colors: GridColors) -> (Vec<Color32>, Vec<Color32>) {
        let ctx = egui::Context::default();
        let area = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let painter = egui::Painter::new(ui.ctx().clone(), egui::LayerId::background(), area);
            let brush = Brush {
                painter: &painter,
                view: Viewport {
                    offset: Point { x: 0, y: 0 },
                    scale,
                    rect: area,
                },
            };
            draw(&brush, 12, 60, colors);
        });
        // There is no painter to hand the font textures to.
        output.textures_delta.clear();
        let mut lines = Vec::new();
        let mut fills = Vec::new();
        for clipped in output.shapes {
            match clipped.shape {
                Shape::LineSegment { stroke, .. } => lines.push(stroke.color),
                Shape::Rect(rect) => fills.push(rect.fill),
                _ => {}
            }
        }
        lines.sort_by_key(Color32::r);
        lines.dedup();
        (lines, fills)
    }

    #[test]
    fn draw_takes_its_colors_from_the_theme() {
        for dark in [false, true] {
            let colors = GridColors::new(dark);
            // Distinct from any real theme, so a hardcoded color would show.
            let marked = GridColors {
                minor: Color32::from_rgb(1, 2, 3),
                major: Color32::from_rgb(4, 5, 6),
                ..colors
            };
            assert_eq!(painted(1.0, marked).0, [marked.minor, marked.major]);
            assert_eq!(painted(0.4, marked), (vec![marked.major], vec![marked.fill]));
        }
    }

    #[test]
    fn light_colors_are_foremans() {
        let colors = GridColors::new(false);
        assert_eq!(colors.background, Color32::WHITE);
        assert_eq!(colors.fill, Color32::from_gray(240));
        assert_eq!(colors.minor, Color32::from_gray(230));
        assert_eq!(colors.major, Color32::from_gray(200));
    }

    #[test]
    fn dark_lines_are_dim_but_distinct() {
        let colors = GridColors::new(true);
        for color in [colors.background, colors.minor, colors.major] {
            assert_eq!(color, Color32::from_gray(color.r()), "not gray");
        }
        assert_eq!(colors.background, Color32::from_gray(23));
        assert!(colors.minor.r() <= 50 && colors.major.r() <= 80);
        assert!(colors.minor.r() >= colors.background.r() + 12);
        assert!(colors.major.r() >= colors.minor.r() + 20);
    }

    #[test]
    fn dark_fill_matches_the_lines_it_replaces() {
        let colors = GridColors::new(true);
        // The share of the area one pixel lines cover when `MIN_SPACING` apart.
        let covered = 1.0 - (1.0 - 1.0 / MIN_SPACING).powi(2);
        let background = f32::from(colors.background.r());
        let average = background + covered * (f32::from(colors.minor.r()) - background);
        assert!((f32::from(colors.fill.r()) - average).abs() <= 2.0);
    }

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
