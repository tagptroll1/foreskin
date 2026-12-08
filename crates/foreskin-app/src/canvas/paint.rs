//! Drawing in graph coordinates (`Controls/GraphicsStuff`: rounded rectangles and text that
//! shrinks to fit).

use eframe::egui::text::LayoutJob;
use eframe::egui::{Align, Color32, FontId, Painter, Rect, Shape, Stroke, StrokeKind, TextureId, pos2};
use foreskin_graph::graph::Bounds;
use foreskin_graph::session::Rgb;

use super::transform::Viewport;

/// GDI+ font sizes are points, graph units are pixels at 96 dpi.
pub const fn points(size: f32) -> f32 {
    size * 4.0 / 3.0
}

pub fn color(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.0, rgb.1, rgb.2)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerticalAlign {
    Top,
    Center,
    Bottom,
}

pub struct Brush<'a> {
    pub painter: &'a Painter,
    pub view: Viewport,
}

impl Brush<'_> {
    pub fn rect(&self, area: Bounds) -> Rect {
        let min = self.view.graph_to_screen(area.x as f32, area.y as f32);
        let max = self
            .view
            .graph_to_screen((area.x + area.width) as f32, (area.y + area.height) as f32);
        Rect::from_min_max(min, max)
    }

    pub fn fill_round(&self, area: Bounds, radius: f32, fill: Color32) {
        self.painter
            .rect_filled(self.rect(area), radius * self.view.scale, fill);
    }

    pub fn stroke_round(&self, area: Bounds, radius: f32, width: f32, color: Color32) {
        self.painter.rect_stroke(
            self.rect(area),
            radius * self.view.scale,
            Stroke::new(width * self.view.scale, color),
            StrokeKind::Middle,
        );
    }

    pub fn polygon(&self, corners: &[(i32, i32)], fill: Color32) {
        let screen = corners
            .iter()
            .map(|&(x, y)| self.view.graph_to_screen(x as f32, y as f32))
            .collect();
        self.painter.add(Shape::convex_polygon(screen, fill, Stroke::NONE));
    }

    /// The top left corner of a rounded rectangle, cut along its diagonal.
    pub fn flag(&self, area: Bounds, radius: f32, fill: Color32) {
        let (left, top) = (area.x as f32, area.y as f32);
        let mut corners: Vec<(f32, f32)> = (0..=6)
            .map(|step| {
                let angle = std::f32::consts::PI * (1.0 + step as f32 / 12.0);
                (
                    left + radius + radius * angle.cos(),
                    top + radius + radius * angle.sin(),
                )
            })
            .collect();
        corners.push((left + area.width as f32, top));
        corners.push((left, top + area.height as f32));
        let screen = corners
            .into_iter()
            .map(|(x, y)| self.view.graph_to_screen(x, y))
            .collect();
        self.painter.add(Shape::convex_polygon(screen, fill, Stroke::NONE));
    }

    pub fn image(&self, texture: TextureId, area: Bounds) {
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        self.painter.image(texture, self.rect(area), uv, Color32::WHITE);
    }

    /// The outline of the circle inside `area`.
    pub fn ring(&self, area: Bounds, width: f32, color: Color32) {
        let screen = self.rect(area);
        let stroke = Stroke::new(width * self.view.scale, color);
        self.painter
            .circle_stroke(screen.center(), screen.width() / 2.0, stroke);
    }

    /// Left aligned text with its top left corner at `x`, `y`, without wrapping.
    pub fn label(&self, text: &str, x: i32, y: i32, size: f32, color: Color32, bold: bool) {
        let scale = self.view.scale;
        if size * scale < 1.0 || text.is_empty() {
            return;
        }
        let font = FontId::proportional(size * scale);
        let galley = self.painter.layout_no_wrap(text.to_string(), font, color);
        let position = self.view.graph_to_screen(x as f32, y as f32);
        if bold {
            let offset = pos2(position.x + 0.6 * scale, position.y);
            self.painter.galley(offset, galley.clone(), color);
        }
        self.painter.galley(position, galley, color);
    }

    /// One black line in the top left of `area`, shrunk by half points until it fits the
    /// width.
    pub fn single_line(&self, text: &str, area: Bounds, size: f32) {
        let mut size = size;
        while size > points(1.0) {
            let font = FontId::proportional(size);
            let galley = self.painter.layout_no_wrap(text.to_string(), font, Color32::BLACK);
            if galley.size().x <= area.width as f32 {
                break;
            }
            size -= points(0.5);
        }
        self.label(text, area.x, area.y, size, Color32::BLACK, false);
    }

    /// Black text centred on `x`; `y` is the top, middle or bottom of it. `size` and `wrap`
    /// are in graph units. egui has no bold font, so bold text is drawn twice.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&self, text: &str, x: f32, y: f32, align: VerticalAlign, size: f32, wrap: f32, bold: bool) {
        let scale = self.view.scale;
        // Below a pixel there is nothing to see.
        if size * scale < 1.0 || text.is_empty() {
            return;
        }
        let font = FontId::proportional(size * scale);
        let mut job = LayoutJob::simple(text.to_string(), font, Color32::BLACK, wrap * scale);
        job.halign = Align::Center;
        let galley = self.painter.layout_job(job);
        let mut position = self.view.graph_to_screen(x, y);
        position.y -= match align {
            VerticalAlign::Top => 0.0,
            VerticalAlign::Center => galley.size().y / 2.0,
            VerticalAlign::Bottom => galley.size().y,
        };
        if bold {
            let offset = pos2(position.x + 0.6 * scale, position.y);
            self.painter.galley(offset, galley.clone(), Color32::BLACK);
        }
        self.painter.galley(position, galley, Color32::BLACK);
    }

    /// `GraphicsStuff.DrawText`: shrinks the font by half points until the wrapped text fits
    /// the height of `area`. Returns the width of the text.
    pub fn fitted_text(&self, text: &str, area: Bounds, align: VerticalAlign, size: f32) -> i32 {
        let wrap = area.width as f32;
        let mut size = size;
        let measured = loop {
            let galley = self
                .painter
                .layout(text.to_string(), FontId::proportional(size), Color32::BLACK, wrap);
            if galley.size().y <= area.height as f32 || size <= points(1.0) {
                break galley.size();
            }
            size -= points(0.5);
        };
        let x = area.x as f32 + area.width as f32 / 2.0;
        let y = match align {
            VerticalAlign::Top => area.y as f32,
            VerticalAlign::Center => area.y as f32 + area.height as f32 / 2.0,
            VerticalAlign::Bottom => (area.y + area.height) as f32,
        };
        self.text(text, x, y, align, size, wrap, false);
        measured.x as i32
    }
}
