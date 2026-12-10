use eframe::egui::{self, Rect, pos2};
use foreskin_graph::save::{ShapeAnnotation, TextAnnotation};

use super::*;
use crate::canvas::annotations::{shape_defaults, text_defaults};

fn text() -> Annotation {
    Annotation::Text(TextAnnotation {
        text: "Note".to_string(),
        font_family: "Arial".to_string(),
        font_size: 12.5,
        font_style: 2,
        text_align: 2,
        width: 120,
        height: 40,
        ..TextAnnotation::default()
    })
}

fn shape() -> Annotation {
    Annotation::Shape(ShapeAnnotation {
        shape_type: "Ellipse".to_string(),
        border_width: 50,
        width: 90,
        height: 60,
        ..ShapeAnnotation::default()
    })
}

#[test]
fn ok_keeps_the_look_for_new_annotations() {
    let mut settings = Settings::default();
    save_defaults(&mut settings, &text());
    save_defaults(&mut settings, &shape());

    let Annotation::Text(text) = text() else {
        unreachable!();
    };
    let defaults = text_defaults(&settings);
    assert_eq!(settings.annot_text_font_size, "12.5");
    assert_eq!((defaults.font_family.as_str(), defaults.font_size), ("Arial", 12.5));
    assert_eq!((defaults.font_style, defaults.text_align), (2, 2));
    assert_eq!(
        (defaults.text_color, defaults.back_color),
        (text.text_color, text.back_color)
    );

    let defaults = shape_defaults(&settings);
    assert_eq!(defaults.kind.name(), "Ellipse");
    assert_eq!(defaults.border_width, 50);
    assert_eq!(settings.annot_shape_fill_color_argb, 0x5050_A0FF);
}

#[test]
fn the_default_settings_give_the_default_look() {
    let settings = Settings::default();
    assert_eq!(text_defaults(&settings), Default::default());
    assert_eq!(shape_defaults(&settings), Default::default());
}

#[test]
fn cancel_restores_or_removes() {
    let mut layer = AnnotationLayer::default();
    let id = layer.push(shape());
    let mut window = PropertiesWindow::default();
    window.open(&mut layer, PropertiesRequest { id, new: false });
    assert!(window.is_open());
    // The border input holds 0 to 20.
    let clamped = matches!(layer.get(id), Some(Annotation::Shape(s)) if s.border_width == 20);
    assert!(clamped);
    let open = window.open.take().unwrap();
    cancel(&mut layer, open.request, open.original);
    assert_eq!(layer.to_vec(), [shape()]);

    cancel(&mut layer, PropertiesRequest { id, new: true }, shape());
    assert!(layer.is_empty());
}

/// The windows draw and stay open until told otherwise.
#[test]
fn both_windows_are_drawn() {
    for annotation in [text(), shape()] {
        let mut layer = AnnotationLayer::default();
        let id = layer.push(annotation);
        let mut window = PropertiesWindow::default();
        window.open(&mut layer, PropertiesRequest { id, new: false });
        let mut open = window.open.take().unwrap();
        let before = layer.get(id).unwrap().clone();

        let ctx = egui::Context::default();
        for frame in 0..3 {
            open.frames = frame;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_max(pos2(0.0, 0.0), pos2(800.0, 600.0))),
                ..Default::default()
            };
            let mut closed = None;
            let mut output = ctx.run_ui(input, |ui| {
                closed = view::show(ui.ctx(), layer.get_mut(id).unwrap(), &mut open);
            });
            output.textures_delta.clear();
            assert_eq!(closed, None);
        }
        assert_eq!(layer.get(id), Some(&before));
    }
}
