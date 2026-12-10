//! Font and box sizing of text annotations (`TextAnnotationLayout`, `TextAnnotationElement`).
//! Measuring text needs fonts, so it is passed in: the natural size of the text in graph
//! units, as `Graphics.MeasureString` gives it.

use crate::nodes::Point;
use crate::save::{ColorData, TextAnnotation};

pub const DEFAULT_PADDING: i32 = 16;
pub const MIN_BOX_WIDTH: i32 = 60;
pub const MIN_BOX_HEIGHT: i32 = 30;
pub const MIN_FONT_SIZE: f32 = 6.0;
pub const MAX_FONT_SIZE: f32 = 288.0;

const NEW_WIDTH: i32 = 200;
const NEW_HEIGHT: i32 = 60;
const NEW_TEXT: &str = "Label";

/// `System.Drawing.FontStyle` bits.
pub struct FontStyle;

impl FontStyle {
    pub const BOLD: i32 = 1;
    pub const ITALIC: i32 = 2;
    pub const UNDERLINE: i32 = 4;
    pub const STRIKEOUT: i32 = 8;
}

/// `System.Drawing.StringAlignment`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Near,
    Center,
    Far,
}

impl TextAlign {
    /// Anything unknown is centred.
    pub fn from_index(index: i32) -> Self {
        match index {
            0 => Self::Near,
            2 => Self::Far,
            _ => Self::Center,
        }
    }

    pub fn index(self) -> i32 {
        match self {
            Self::Near => 0,
            Self::Center => 1,
            Self::Far => 2,
        }
    }
}

/// How new labels look (the `AnnotText*` settings).
#[derive(Debug, Clone, PartialEq)]
pub struct TextDefaults {
    pub font_family: String,
    pub font_size: f32,
    pub font_style: i32,
    pub text_color: ColorData,
    pub back_color: ColorData,
    pub text_align: i32,
}

impl Default for TextDefaults {
    fn default() -> Self {
        Self {
            font_family: "Segoe UI".to_string(),
            font_size: 14.0,
            font_style: FontStyle::BOLD,
            text_color: ColorData::new(255, 0, 0, 0),
            back_color: ColorData::new(0, 0, 0, 0),
            text_align: 1,
        }
    }
}

/// A size no font can have gets Foreman's fallback font.
pub(super) fn normalize(text: &mut TextAnnotation) {
    if !(text.font_size > 0.0 && text.font_size.is_finite()) {
        text.font_family = "Segoe UI".to_string();
        text.font_size = 14.0;
        text.font_style = FontStyle::BOLD;
    }
    text.text_align = TextAlign::from_index(text.text_align).index();
}

/// The box around `text`; `natural` is not asked for empty text.
pub fn measure_box_for_text(text: &str, natural: impl FnOnce() -> (f32, f32)) -> (i32, i32) {
    if text.is_empty() {
        return (MIN_BOX_WIDTH, MIN_BOX_HEIGHT);
    }
    let (width, height) = natural();
    (
        MIN_BOX_WIDTH.max((width.ceil() as i32).saturating_add(DEFAULT_PADDING)),
        MIN_BOX_HEIGHT.max((height.ceil() as i32).saturating_add(DEFAULT_PADDING)),
    )
}

/// Sets width and height around the unchanged centre.
pub fn fit_box_to_text(text: &mut TextAnnotation, natural: impl FnOnce(&TextAnnotation) -> (f32, f32)) {
    (text.width, text.height) = measure_box_for_text(&text.text, || natural(text));
}

/// The font size after a resize: scaled by the geometric mean of both sides' growth.
pub fn compute_resize_font_size(
    start_size: f32,
    start_width: i32,
    start_height: i32,
    new_width: i32,
    new_height: i32,
) -> f32 {
    if start_width <= 0 || start_height <= 0 {
        return start_size;
    }
    let growth_x = f64::from(new_width) / f64::from(start_width);
    let growth_y = f64::from(new_height) / f64::from(start_height);
    let scale = (growth_x * growth_y).sqrt() as f32;
    (start_size * scale).clamp(MIN_FONT_SIZE, MAX_FONT_SIZE)
}

pub fn nearly_equal_font_size(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.05
}

pub fn set_font_size(text: &mut TextAnnotation, size: f32) {
    let size = size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
    if !nearly_equal_font_size(text.font_size, size) {
        text.font_size = size;
    }
}

/// "Add Text": a label centred on `at`.
pub fn new_text(
    defaults: &TextDefaults,
    at: Point,
    natural: impl FnOnce(&TextAnnotation) -> (f32, f32),
) -> TextAnnotation {
    let mut text = TextAnnotation {
        text: NEW_TEXT.to_string(),
        font_family: defaults.font_family.clone(),
        font_size: defaults.font_size,
        font_style: defaults.font_style,
        text_color: defaults.text_color,
        back_color: defaults.back_color,
        text_align: defaults.text_align,
        x: at.x,
        y: at.y,
        width: NEW_WIDTH,
        height: NEW_HEIGHT,
    };
    normalize(&mut text);
    fit_box_to_text(&mut text, natural);
    text
}
