//! `Annotations/AnnotationJsonTests.cs`.

use serde_json::json;

use super::super::*;

#[test]
fn text_annotation_round_trips() {
    let original = Annotation::Text(TextAnnotation {
        x: 12,
        y: 34,
        width: 100,
        height: 50,
        text: "Label".to_string(),
        font_family: "Arial".to_string(),
        font_size: 16.0,
        font_style: 1,
        text_color: ColorData::new(255, 10, 20, 30),
        back_color: ColorData::new(128, 40, 50, 60),
        text_align: 2,
    });

    let value = annotation_to_value(&original).expect("serializes");

    assert_eq!(value["Type"], "Text");
    assert_eq!(annotation_from_value(&value), Some(original));
}

#[test]
fn shape_annotation_round_trips() {
    let original = Annotation::Shape(ShapeAnnotation {
        x: 1,
        y: 2,
        width: 80,
        height: 90,
        shape_type: "Ellipse".to_string(),
        fill_color: ColorData::new(80, 1, 2, 3),
        border_color: ColorData::new(255, 4, 5, 6),
        border_width: 3,
    });

    let value = annotation_to_value(&original).expect("serializes");

    assert_eq!(annotation_from_value(&value), Some(original));
}

#[test]
fn an_unknown_type_is_skipped() {
    let root = json!({
        "Annotations": [
            { "Type": "Text", "X": 0, "Y": 0, "Width": 10, "Height": 10, "Text": "ok" },
            { "Type": "Unknown", "X": 0, "Y": 0, "Width": 1, "Height": 1 }
        ]
    });

    let list = annotations_from_root(&root).expect("one annotation");

    assert_eq!(list.len(), 1);
    assert!(matches!(list[0], Annotation::Text(_)));
}
