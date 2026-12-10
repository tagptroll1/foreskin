//! Port of `TextAnnotationElementTests` and the measuring test of
//! `TextAnnotationLayoutTests`, with egui's fonts.

use eframe::egui;
use foreskin_graph::annotations::{
    MIN_BOX_HEIGHT, MIN_BOX_WIDTH, TextDefaults, fit_box_to_text, measure_box_for_text, new_text, set_font_size,
};
use foreskin_graph::nodes::Point;
use foreskin_graph::save::TextAnnotation;

use super::*;

/// A context with its fonts loaded.
fn context() -> Context {
    let ctx = egui::Context::default();
    let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
    // There is no painter to hand the font textures to.
    output.textures_delta.clear();
    ctx
}

fn label(ctx: &Context, text: &str, at: Point) -> TextAnnotation {
    let mut label = new_text(&TextDefaults::default(), at, |t| measure(ctx, t));
    label.text = text.to_string();
    label
}

#[test]
fn measure_box_for_label_text_is_larger_than_the_minimum() {
    let ctx = context();
    let text = TextAnnotation {
        text: "Hello".to_string(),
        font_size: 14.0,
        font_style: FontStyle::BOLD,
        ..TextAnnotation::default()
    };
    let (width, height) = measure_box_for_text(&text.text, || measure(&ctx, &text));
    assert!(width > MIN_BOX_WIDTH, "{width}");
    assert!(height > MIN_BOX_HEIGHT, "{height}");
}

#[test]
fn fit_box_to_text_preserves_the_center() {
    let ctx = context();
    let mut annotation = label(&ctx, "Hello", Point::new(100, 200));
    let (width, height) = (annotation.width, annotation.height);

    set_font_size(&mut annotation, 24.0);
    fit_box_to_text(&mut annotation, |t| measure(&ctx, t));

    assert_eq!((annotation.x, annotation.y), (100, 200));
    assert!(annotation.width >= width);
    assert!(annotation.height >= height);
}

#[test]
fn a_larger_font_grows_the_fitted_box() {
    let ctx = context();
    let mut annotation = label(&ctx, "Scale me", Point::new(50, 50));
    fit_box_to_text(&mut annotation, |t| measure(&ctx, t));
    let width = annotation.width;

    set_font_size(&mut annotation, 28.0);
    fit_box_to_text(&mut annotation, |t| measure(&ctx, t));

    assert!(annotation.width > width);
    assert!((annotation.font_size - 28.0).abs() < 0.01);
}

#[test]
fn huge_text_is_measured_scaled_up() {
    let ctx = context();
    let mut text = label(&ctx, "Wide", Point::default());
    text.font_size = 48.0;
    let small = measure(&ctx, &text);
    text.font_size = 288.0;
    let large = measure(&ctx, &text);
    assert!((large.0 / small.0 - 6.0).abs() < 0.5, "{small:?} {large:?}");
}

#[test]
fn colors_convert_to_argb_and_back() {
    for argb in [-16_777_216, 0, 5_278_975, -600_016_676] {
        assert_eq!(color_to_argb(color_from_argb(argb)), argb);
    }
    assert_eq!(color_from_argb(-600_016_676), ColorData::new(220, 60, 120, 220));
}
