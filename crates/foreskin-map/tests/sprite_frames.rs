//! Frame math: which rectangle of which image a sprite definition means.

use foreskin_map::sprites::{Definition, Facing, Layer, Variant, layers, parse_definitions, plan};
use serde_json::{Value, json};

/// The crop of the only layer.
fn crop(value: &Value, facing: Facing) -> (String, [u32; 4]) {
    let found = layers(value, facing).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    rectangle(&found[0])
}

fn rectangle(layer: &Layer) -> (String, [u32; 4]) {
    (layer.filename.clone(), [layer.x, layer.y, layer.width, layer.height])
}

#[test]
fn directions_and_frames_pick_the_cell() {
    let rotated = json!({"filename": "a", "width": 10, "height": 20, "direction_count": 8,
        "frame_count": 3, "line_length": 4, "x": 100, "y": 200});
    // East is direction 2 of 8, so frame 6: second line, third column.
    assert_eq!(crop(&rotated, Facing::East).1, [120, 220, 10, 20]);
    // West is frame 18: fifth line, third column.
    assert_eq!(crop(&rotated, Facing::West).1, [120, 280, 10, 20]);
    assert_eq!(crop(&rotated, Facing::North).1, [100, 200, 10, 20]);

    // Without a line length the directions of a still picture lie side by side.
    let still = json!({"filename": "a", "size": 8, "direction_count": 64});
    assert_eq!(crop(&still, Facing::South).1, [256, 0, 8, 8]);
    // An animation has a line for each direction.
    let animated = json!({"filename": "a", "size": [8, 4], "direction_count": 4, "frame_count": 5});
    assert_eq!(crop(&animated, Facing::South).1, [0, 8, 8, 4]);
}

#[test]
fn several_files_and_stripes() {
    let files = json!({"filenames": ["a", "b"], "lines_per_file": 2, "line_length": 2,
        "direction_count": 8, "size": 10});
    // South is picture 4: the third line, which starts the second file.
    assert_eq!(crop(&files, Facing::South), ("b".into(), [0, 0, 10, 10]));
    assert_eq!(crop(&files, Facing::East), ("a".into(), [0, 10, 10, 10]));

    let stripes = json!({"width": 10, "height": 10, "frame_count": 4, "stripes": [
        {"filename": "first", "width_in_frames": 2, "height_in_frames": 2, "x": 30},
        {"filename": "second", "width_in_frames": 2, "height_in_frames": 2},
    ]});
    assert_eq!(crop(&stripes, Facing::North), ("first".into(), [30, 0, 10, 10]));
}

#[test]
fn layers_stack_without_shadows() {
    let value = json!({"layers": [
        {"filename": "body", "width": 128, "height": 64, "scale": 0.5, "shift": [0.25, -0.5]},
        {"filename": "shadow", "width": 10, "height": 10, "draw_as_shadow": true},
        {"layers": [{"filename": "top", "size": 32, "shift": {"x": 1, "y": 2}, "tint": {"r": 255, "g": 0}}]},
    ]});
    let found = layers(&value, Facing::North).unwrap();
    let names: Vec<&str> = found.iter().map(|l| l.filename.as_str()).collect();
    assert_eq!(names, ["body", "top"]);
    // At scale 0.5, 64 pixels are a tile.
    assert_eq!(found[0].tile_size(), [2.0, 1.0]);
    assert_eq!(found[0].shift, [0.25, -0.5]);
    assert_eq!(found[1].tile_size(), [1.0, 1.0]);
    assert_eq!(found[1].shift, [1.0, 2.0]);
    assert_eq!(found[1].tint, Some([1.0, 0.0, 0.0, 1.0]));
}

#[test]
fn four_way_forms() {
    let named = json!({"north": {"filename": "n", "size": 4}, "west": {"filename": "w", "size": 4}});
    assert_eq!(crop(&named, Facing::West).0, "w");
    // A missing side looks like the north.
    assert_eq!(crop(&named, Facing::East).0, "n");

    let sheet = json!({"sheet": {"filename": "s", "width": 10, "height": 5}});
    assert_eq!(crop(&sheet, Facing::West).1, [30, 0, 10, 5]);
    let two = json!({"sheets": [{"filename": "s", "size": 10, "frames": 2},
        {"filename": "d", "size": 10, "draw_as_shadow": true}]});
    assert_eq!(crop(&two, Facing::South).1, [0, 0, 10, 10]);
    assert_eq!(crop(&two, Facing::West).1, [10, 0, 10, 10]);

    // Storage tanks and boilers nest theirs.
    let tank = json!({"picture": {"sheet": {"filename": "t", "size": 6}}, "gas_flow": {}});
    assert_eq!(crop(&tank, Facing::East).1, [6, 0, 6, 6]);
}

#[test]
fn unknown_forms_have_no_picture() {
    for value in [
        json!({}),
        json!("text"),
        json!({"filename": "a"}),
        json!({"layers": [{"filename": "a", "size": 4}, {"nonsense": true}]}),
        json!({"filename": "a", "size": 4, "draw_as_shadow": true}),
    ] {
        assert_eq!(layers(&value, Facing::North), None, "{value}");
    }
}

#[test]
fn bad_lines_cost_only_themselves() {
    let text = "{\"name\":\"a\",\"type\":\"wall\",\"graphics\":[]}\nnot json\n\n{\"name\":\"b\",\"type\":\"wall\"}\n";
    let names: Vec<String> = parse_definitions(text).into_iter().map(|d| d.name).collect();
    assert_eq!(names, ["a", "b"]);
}

#[test]
fn a_resource_shows_its_richest_stage() {
    let exported = json!({"name": "iron-ore", "type": "resource",
        "graphics": {"stages": {"sheet": {"filename": "ore", "size": 128, "frame_count": 8,
            "variation_count": 8, "scale": 0.5}}}});
    let definition: Definition = serde_json::from_value(exported).unwrap();
    let variants = plan(&definition);
    assert_eq!(variants.len(), 1);
    assert_eq!(variants[0].0, Variant::Facing(Facing::North));
    assert_eq!(rectangle(&variants[0].1[0]).1, [0, 0, 128, 128]);
}
