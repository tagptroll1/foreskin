//! Annotations on the canvas: drawing (`draw`), mouse handling (`interact`), the defaults
//! from the settings and text measuring. The model is `foreskin_graph::annotations`.

pub(super) mod draw;
pub mod interact;

#[cfg(test)]
mod tests;

use eframe::egui::{Color32, Context, FontId, LayerId, vec2};
use foreskin_graph::annotations::{AnnotationId, FontStyle, ShapeDefaults, ShapeKind, TextDefaults};
use foreskin_graph::save::{ColorData, TextAnnotation};

use crate::canvas::paint::points;
use crate::settings::store::Settings;

/// Larger text is measured and drawn scaled up from this size, to spare the font atlas.
const LARGEST_GLYPHS: f32 = 64.0;

/// A properties window to be opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PropertiesRequest {
    pub id: AnnotationId,
    /// Just added by "Add Text": cancelling removes it.
    pub new: bool,
}

/// `Color.FromArgb(int)`.
pub fn color_from_argb(argb: i32) -> ColorData {
    let [a, r, g, b] = argb.to_be_bytes();
    ColorData::new(a, r, g, b)
}

/// `Color.ToArgb`.
pub fn color_to_argb(color: ColorData) -> i32 {
    i32::from_be_bytes([color.a, color.r, color.g, color.b])
}

pub fn text_defaults(settings: &Settings) -> TextDefaults {
    TextDefaults {
        font_family: settings.annot_text_font_family.clone(),
        font_size: settings.annot_text_font_size.trim().parse().unwrap_or(14.0),
        font_style: settings.annot_text_font_style,
        text_color: color_from_argb(settings.annot_text_color_argb),
        back_color: color_from_argb(settings.annot_text_back_color_argb),
        text_align: settings.annot_text_align,
    }
}

pub fn shape_defaults(settings: &Settings) -> ShapeDefaults {
    ShapeDefaults {
        kind: if settings.annot_shape_type == 1 {
            ShapeKind::Ellipse
        } else {
            ShapeKind::Rectangle
        },
        fill_color: color_from_argb(settings.annot_shape_fill_color_argb),
        border_color: color_from_argb(settings.annot_shape_border_color_argb),
        border_width: settings.annot_shape_border_width,
    }
}

/// The natural size of the text in graph units, with the margin of `Graphics.MeasureString`
/// (a sixth of the font size on both sides). egui has no bold font to measure, so bold text is
/// taken to be a tenth wider. Only works once `ctx` has run a frame.
pub fn measure(ctx: &Context, text: &TextAnnotation) -> (f32, f32) {
    let size = points(text.font_size);
    let glyphs = size.min(LARGEST_GLYPHS);
    let painter = ctx.layer_painter(LayerId::background());
    let galley = painter.layout_no_wrap(text.text.clone(), FontId::proportional(glyphs), Color32::BLACK);
    let bold = text.font_style & FontStyle::BOLD != 0;
    let weight = if bold { 1.1 } else { 1.0 };
    let measured = galley.size();
    let natural = vec2(measured.x * weight + glyphs / 3.0, measured.y) * (size / glyphs);
    (natural.x, natural.y)
}
