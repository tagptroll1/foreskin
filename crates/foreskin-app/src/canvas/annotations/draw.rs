//! Draws the annotations (`TextAnnotationElement.Draw`, `ShapeAnnotationElement.Draw`).

use std::collections::BTreeSet;

use eframe::egui::emath::TSTransform;
use eframe::egui::epaint::TextShape;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{Color32, FontId, Rect, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use foreskin_graph::annotations::{AnnotationId, AnnotationLayer, FontStyle, Handle, ShapeKind, TextAlign};
use foreskin_graph::graph::Bounds;
use foreskin_graph::save::{Annotation, ColorData, ShapeAnnotation, TextAnnotation};

use super::LARGEST_GLYPHS;
use crate::canvas::paint::{Brush, points};

const HIGHLIGHT_WIDTH: f32 = 2.5;

pub fn color(c: ColorData) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

fn highlight_color() -> Color32 {
    Color32::from_rgba_unmultiplied(80, 160, 255, 220)
}

pub fn draw(brush: &Brush, layer: &AnnotationLayer, selected: &BTreeSet<AnnotationId>) {
    for (id, annotation) in layer.iter() {
        let selected = selected.contains(&id);
        let area = brush.rect(annotation.bounds());
        if selected {
            let stroke = Stroke::new(HIGHLIGHT_WIDTH, highlight_color());
            brush
                .painter
                .rect_stroke(area.expand(HIGHLIGHT_WIDTH), 0.0, stroke, StrokeKind::Middle);
        }
        match annotation {
            Annotation::Text(text) => draw_text(brush, text, area),
            Annotation::Shape(shape) => draw_shape(brush, shape, area),
        }
        if selected {
            draw_handles(brush, annotation);
        }
    }
}

fn draw_handles(brush: &Brush, annotation: &Annotation) {
    let scale = brush.view.scale;
    let width = (0.5 * scale).max(1.0);
    let stroke = Stroke::new(width, Color32::from_rgb(60, 100, 200));
    for handle in Handle::ALL {
        let square = brush.rect(annotation.handle_rect(handle, scale));
        brush.painter.rect_filled(square, 0.0, Color32::WHITE);
        brush.painter.rect_stroke(square, 0.0, stroke, StrokeKind::Middle);
    }
}

fn draw_text(brush: &Brush, text: &TextAnnotation, area: Rect) {
    if text.back_color.a > 0 {
        brush.painter.rect_filled(area, 0.0, color(text.back_color));
    }
    let size = points(text.font_size) * brush.view.scale;
    // Below a pixel there is nothing to see.
    if text.text.is_empty() || size < 1.0 {
        return;
    }
    let glyphs = size.min(LARGEST_GLYPHS);
    let factor = size / glyphs;
    let ink = color(text.text_color);
    let line = |on: bool| {
        if on {
            Stroke::new((glyphs / 16.0).max(1.0), ink)
        } else {
            Stroke::NONE
        }
    };
    let format = TextFormat {
        font_id: FontId::proportional(glyphs),
        color: ink,
        italics: text.font_style & FontStyle::ITALIC != 0,
        underline: line(text.font_style & FontStyle::UNDERLINE != 0),
        strikethrough: line(text.font_style & FontStyle::STRIKEOUT != 0),
        ..TextFormat::default()
    };
    let mut job = LayoutJob::single_section(text.text.clone(), format);
    job.wrap.max_width = f32::INFINITY;
    let galley = brush.painter.layout_job(job);

    let drawn = galley.size() * factor;
    let margin = size / 6.0;
    let x = match TextAlign::from_index(text.text_align) {
        TextAlign::Near => area.min.x + margin,
        TextAlign::Center => area.center().x - drawn.x / 2.0,
        TextAlign::Far => area.max.x - margin - drawn.x,
    };
    let position = pos2(x, area.center().y - drawn.y / 2.0);
    let painter = brush.painter.with_clip_rect(area);
    // egui has no bold font, so bold text is drawn twice.
    let bold = text.font_style & FontStyle::BOLD != 0;
    let shifts = [Some(0.0), bold.then_some(size / 24.0)];
    for shift in shifts.into_iter().flatten() {
        let mut shape = Shape::from(TextShape::new(pos2(0.0, 0.0), galley.clone(), ink));
        shape.transform(TSTransform::new(position.to_vec2() + vec2(shift, 0.0), factor));
        painter.add(shape);
    }
}

fn draw_shape(brush: &Brush, shape: &ShapeAnnotation, area: Rect) {
    let kind = ShapeKind::from_name(&shape.shape_type);
    if shape.fill_color.a > 0 {
        let fill = color(shape.fill_color);
        match kind {
            ShapeKind::Rectangle => {
                brush.painter.rect_filled(area, 0.0, fill);
            }
            ShapeKind::Ellipse => {
                let radius = area.size() / 2.0;
                brush.painter.add(Shape::ellipse_filled(area.center(), radius, fill));
            }
        }
    }
    if shape.border_width > 0 && shape.border_color.a > 0 {
        let width = shape.border_width as f32 * brush.view.scale;
        let stroke = Stroke::new(width, color(shape.border_color));
        // The border lies inside the box.
        match kind {
            ShapeKind::Rectangle => {
                brush.painter.rect_stroke(area, 0.0, stroke, StrokeKind::Inside);
            }
            ShapeKind::Ellipse => {
                let radius = (area.size() / 2.0 - Vec2::splat(width / 2.0)).max(Vec2::ZERO);
                brush.painter.add(Shape::ellipse_stroke(area.center(), radius, stroke));
            }
        }
    }
}

/// The dashed outline of the shape being drawn.
pub fn draw_zone(brush: &Brush, zone: Bounds) {
    if zone.width <= 0 || zone.height <= 0 {
        return;
    }
    let area = brush.rect(zone);
    let corners = [
        area.left_top(),
        area.right_top(),
        area.right_bottom(),
        area.left_bottom(),
        area.left_top(),
    ];
    let stroke = Stroke::new(2.0, Color32::from_rgba_unmultiplied(60, 120, 220, 200));
    brush.painter.extend(Shape::dashed_line(&corners, stroke, 6.0, 2.0));
}
