//! Ports of `TextAnnotationLayoutTests`, `AnnotationClipboardCodecTests` and
//! `GraphExportBoundsTests`. The layout test that measures text and
//! `TextAnnotationElementTests` need fonts and live in `foreskin-app::canvas::annotations`.

use super::*;
use crate::nodes::Point;
use crate::save::{ShapeAnnotation, TextAnnotation};

fn area(x: i32, y: i32, width: i32, height: i32) -> Bounds {
    Bounds { x, y, width, height }
}

fn shape(x: i32, y: i32, width: i32, height: i32) -> Annotation {
    Annotation::Shape(ShapeAnnotation {
        x,
        y,
        width,
        height,
        ..ShapeAnnotation::default()
    })
}

#[test]
fn measure_box_for_empty_text_is_the_minimum() {
    let size = measure_box_for_text("", || panic!("empty text is not measured"));
    assert_eq!(size, (MIN_BOX_WIDTH, MIN_BOX_HEIGHT));
}

#[test]
fn measured_text_is_padded() {
    assert_eq!(measure_box_for_text("Hello", || (50.2, 24.5)), (67, 41));
    let small = measure_box_for_text("a", || (1.0, 1.0));
    assert_eq!(small, (MIN_BOX_WIDTH, MIN_BOX_HEIGHT));
}

#[test]
fn doubling_the_box_doubles_the_font() {
    assert!((compute_resize_font_size(14.0, 100, 50, 200, 100) - 28.0).abs() < 0.01);
}

#[test]
fn an_invalid_start_size_keeps_the_font() {
    assert_eq!(compute_resize_font_size(14.0, 0, 50, 200, 100), 14.0);
}

#[test]
fn the_font_is_clamped_to_the_maximum() {
    assert_eq!(compute_resize_font_size(200.0, 10, 10, 1000, 1000), MAX_FONT_SIZE);
}

#[test]
fn nearly_equal_font_sizes() {
    assert!(nearly_equal_font_size(14.0, 14.04));
    assert!(!nearly_equal_font_size(14.0, 14.1));
}

#[test]
fn read_annotations_round_trips_the_wire_payload() {
    let original = Annotation::Text(TextAnnotation {
        x: 10,
        y: 20,
        width: 120,
        height: 40,
        text: "Note".to_string(),
        font_size: 12.0,
        ..TextAnnotation::default()
    });
    let json = merge_annotations_into_fragment("{}", std::slice::from_ref(&original));
    assert_eq!(read_annotations(&json), Some(vec![original]));
}

#[test]
fn read_annotations_without_an_array_is_none() {
    assert_eq!(read_annotations("{\"Object\":\"ProductionGraph\"}"), None);
}

#[test]
fn merging_adds_the_annotations_array() {
    let fragment = "{\"Object\":\"ProductionGraph\",\"Version\":8,\"Nodes\":[]}";
    let merged = merge_annotations_into_fragment(fragment, &[shape(1, 2, 30, 40)]);
    // Foreman reads the discriminator only as the first property.
    assert!(merged.starts_with(
        "{\"Object\":\"ProductionGraph\",\"Version\":8,\"Nodes\":[],\"Annotations\":[{\"Type\":\"Shape\","
    ));
    let restored = read_annotations(&merged).unwrap();
    assert_eq!(restored.len(), 1);
    assert!(matches!(restored[0], Annotation::Shape(_)));
    // Merging again replaces the array.
    let again = merge_annotations_into_fragment(&merged, &[shape(5, 6, 30, 40)]);
    assert_eq!(read_annotations(&again), Some(vec![shape(5, 6, 30, 40)]));
}

#[test]
fn merging_into_invalid_json_returns_it_unchanged() {
    let text = Annotation::Text(TextAnnotation::default());
    assert_eq!(merge_annotations_into_fragment("not json", &[text]), "not json");
}

#[test]
fn export_bounds_of_nothing_are_empty() {
    let result = export_bounds(Bounds::default(), []);
    assert_eq!(result, Bounds::default());
    assert!(!is_exportable(result));
}

#[test]
fn export_bounds_of_a_graph_are_its_own() {
    let graph = area(10, 20, 400, 300);
    assert_eq!(export_bounds(graph, []), graph);
}

#[test]
fn export_bounds_of_annotations_only_are_padded() {
    let annotation = area(100, 50, 80, 40);
    let result = export_bounds(Bounds::default(), [annotation]);
    assert_eq!(result.x, annotation.x - ANNOTATION_ONLY_PADDING);
    assert_eq!(result.y, annotation.y - ANNOTATION_ONLY_PADDING);
    assert!(is_exportable(result));
}

#[test]
fn an_annotation_outside_the_graph_grows_the_bounds() {
    let result = export_bounds(area(0, 0, 200, 200), [area(300, 0, 50, 50)]);
    assert_eq!(result, area(0, 0, 350, 200));
}

#[test]
fn scaled_dimensions_are_never_zero() {
    assert_eq!(scaled_width(Bounds::default(), 1.0), 1);
    assert_eq!(scaled_height(Bounds::default(), 1.0), 1);
    assert_eq!(scaled_width(area(0, 0, 3, 3), 0.05), 1);
}

/// `FullGraphExport_AnnotationsOnly_DoesNotThrow`, as far as there is no image export yet.
#[test]
fn a_layer_of_annotations_only_can_be_exported() {
    let layer = AnnotationLayer::load(&[shape(120, 80, 100, 60)], DPI);
    let bounds = layer.export_bounds(Bounds::default());
    assert!(is_exportable(bounds));
    assert_eq!((scaled_width(bounds, 1.0), scaled_height(bounds, 1.0)), (200, 160));
}

#[test]
fn loading_scales_text_boxes_from_the_saved_dpi_and_repairs_bad_values() {
    let text = Annotation::Text(TextAnnotation {
        width: 200,
        height: 60,
        font_size: 0.0,
        text_align: 7,
        ..TextAnnotation::default()
    });
    let mut odd = ShapeAnnotation {
        width: 100,
        height: 100,
        ..ShapeAnnotation::default()
    };
    odd.shape_type = "Star".to_string();
    let layer = AnnotationLayer::load(&[text, Annotation::Shape(odd)], 192);
    let [Annotation::Text(text), Annotation::Shape(odd)] = &layer.to_vec()[..] else {
        panic!("both are kept");
    };
    assert_eq!((text.width, text.height), (100, 30));
    assert_eq!(
        (text.font_size, text.font_style, text.text_align),
        (14.0, FontStyle::BOLD, 1)
    );
    assert_eq!((odd.shape_type.as_str(), odd.width), ("Rectangle", 100));
}

#[test]
fn handles_pick_and_resize() {
    let box_ = shape(100, 100, 200, 100);
    assert_eq!(box_.handle_at(Point::new(200, 150), 1.0), Some(Handle::BottomRight));
    assert_eq!(box_.handle_at(Point::new(0, 100), 1.0), Some(Handle::MiddleLeft));
    assert_eq!(box_.handle_at(Point::new(100, 100), 1.0), None);
    // Outside the box only the handles of a selected one are picked.
    assert!(box_.pick(Point::new(205, 155), true, 1.0));
    assert!(!box_.pick(Point::new(205, 155), false, 1.0));
    // An unselected shape is only grabbed by its edge.
    assert!(!box_.grabs(Point::new(100, 100), false, 1.0));
    assert!(box_.grabs(Point::new(5, 100), false, 1.0));
    assert!(box_.grabs(Point::new(100, 100), true, 1.0));

    let resize = |handle| Resize { start: &box_, handle };
    let resized = |handle, dx, dy| resize(handle).apply(dx, dy).bounds();
    assert_eq!(resized(Handle::BottomRight, 20, 10), area(0, 50, 220, 110));
    assert_eq!(resized(Handle::TopLeft, 500, 500), area(170, 120, 30, 30));
    assert_eq!(resized(Handle::MiddleRight, -500, 40), area(0, 50, 30, 100));
}

#[test]
fn resizing_text_scales_its_font() {
    let text = Annotation::Text(TextAnnotation {
        width: 100,
        height: 50,
        font_size: 14.0,
        ..TextAnnotation::default()
    });
    let resize = Resize {
        start: &text,
        handle: Handle::BottomRight,
    };
    let Annotation::Text(resized) = resize.apply(100, 50) else {
        panic!("still text");
    };
    assert_eq!((resized.width, resized.height), (200, 100));
    assert!((resized.font_size - 28.0).abs() < 0.01);
}

#[test]
fn the_selection_box_has_to_cross_an_edge() {
    let box_ = shape(100, 100, 200, 100);
    assert!(!box_.lasso_intersects_edge(area(50, 80, 50, 20)));
    assert!(box_.lasso_intersects_edge(area(-10, 80, 50, 20)));
    assert!(box_.lasso_intersects_edge(area(-10, 0, 300, 300)));
    assert!(!box_.lasso_intersects_edge(area(300, 0, 10, 10)));
}

#[test]
fn drawn_shapes_have_a_minimum_size() {
    let defaults = ShapeDefaults::default();
    let drawn = |zone| Annotation::Shape(drawn_shape(&defaults, zone, Point::new(7, 9)));
    assert_eq!(drawn(area(0, 0, 100, 10)).bounds(), area(0, 0, 100, 30));
    assert_eq!(drawn(area(0, 0, 10, 10)).bounds(), area(-93, -66, 200, 150));
}
