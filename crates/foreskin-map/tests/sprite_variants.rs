//! Which belt and pipe picture an entity gets, from its definition and its neighbours.

mod common;

use common::TempDir;
use foreskin_map::reader::parse_export;
use foreskin_map::snapshot::{EntityId, MapSnapshot, SurfaceId};
use foreskin_map::sprites::{Definition, Facing, Links, Variant, plan, variants_of};
use serde_json::{Value, json};

use Facing::{East, North, South, West};

const BELT: &str = "transport-belt";

/// A map of one chunk holding the entities, each named after its prototype type.
fn map(entities: &[Value]) -> MapSnapshot {
    let tree = TempDir::new("variants");
    let mut prototypes = serde_json::Map::new();
    for kind in [BELT, "underground-belt", "splitter", "pipe", "pipe-to-ground"] {
        let width = if kind == "splitter" { 2 } else { 1 };
        let corner = json!({"x": 0, "y": 0});
        prototypes.insert(
            kind.into(),
            json!({"type": kind, "tile_width": width, "tile_height": 1,
                "collision_box": {"left_top": corner, "right_bottom": corner}}),
        );
    }
    let index = json!({"mods": {"base": "2.0.60"}, "tiles": {}, "entities": prototypes,
        "surfaces": [{"index": 1, "name": "nauvis", "tiles": ["grass"]}]});
    tree.write("index.json", index.to_string());
    let chunk = json!({"x": 0, "y": 0, "tiles": [[0, 1024]], "entities": entities});
    tree.write("surface-1.jsonl", chunk.to_string());
    parse_export(&tree.join("")).unwrap()
}

/// An entity covering the tile at `x`, `y`.
fn at(kind: &str, x: i32, y: i32, facing: Facing) -> Value {
    let position = json!({"x": f64::from(x) + 0.5, "y": f64::from(y) + 0.5});
    json!({"name": kind, "position": position, "direction": facing.index() * 4})
}

fn underground(x: i32, y: i32, facing: Facing, kind: &str) -> Value {
    let mut entity = at("underground-belt", x, y, facing);
    entity["belt_to_ground_type"] = json!(kind);
    entity
}

/// The variants of the first entity.
fn first(entities: &[Value]) -> Vec<Variant> {
    variants_of(&map(entities), SurfaceId(0), EntityId(0))
}

fn belt(x: i32, y: i32, facing: Facing) -> Value {
    at(BELT, x, y, facing)
}

#[test]
fn a_belt_in_a_line_is_straight() {
    let entities = [belt(5, 5, East), belt(4, 5, East), belt(6, 5, East)];
    assert_eq!(first(&entities), [Variant::BeltStraight(East)]);
}

#[test]
fn one_side_feeder_makes_a_corner() {
    // Heading north, fed from the west by a belt running east: a left turn.
    let left = [belt(5, 5, North), belt(4, 5, East), belt(5, 4, North)];
    assert_eq!(first(&left), [Variant::BeltCurve { from: East, to: North }]);
    // Fed from the east by a belt running west: a right turn.
    let right = [belt(5, 5, North), belt(6, 5, West), belt(5, 4, North)];
    assert_eq!(first(&right), [Variant::BeltCurve { from: West, to: North }]);
}

#[test]
fn side_loading_keeps_a_belt_straight() {
    let behind = [
        belt(5, 5, North),
        belt(4, 5, East),
        belt(5, 6, North),
        belt(5, 4, North),
    ];
    assert_eq!(first(&behind), [Variant::BeltStraight(North)]);
    let both = [belt(5, 5, North), belt(4, 5, East), belt(6, 5, West), belt(5, 4, North)];
    assert_eq!(first(&both), [Variant::BeltStraight(North)]);
}

#[test]
fn belts_end_where_nothing_feeds_or_takes() {
    let straight = Variant::BeltStraight(East);
    assert_eq!(
        first(&[belt(5, 5, East)]),
        [straight, Variant::BeltStart(East), Variant::BeltEnd(East)]
    );
    assert_eq!(
        first(&[belt(5, 5, East), belt(6, 5, East)]),
        [straight, Variant::BeltStart(East)]
    );
    assert_eq!(
        first(&[belt(5, 5, East), belt(4, 5, East)]),
        [straight, Variant::BeltEnd(East)]
    );
    // A belt running at it neither feeds it from behind nor takes from it.
    let head_on = [belt(5, 5, East), belt(4, 5, East), belt(6, 5, West)];
    assert_eq!(first(&head_on), [straight, Variant::BeltEnd(East)]);
}

#[test]
fn undergrounds_and_splitters_connect_belts() {
    // An exit feeds, an entrance does not.
    let exit = [belt(5, 5, East), underground(4, 5, East, "output"), belt(6, 5, East)];
    assert_eq!(first(&exit), [Variant::BeltStraight(East)]);
    let entrance = [belt(5, 5, East), underground(4, 5, East, "input"), belt(6, 5, East)];
    assert_eq!(
        first(&entrance),
        [Variant::BeltStraight(East), Variant::BeltStart(East)]
    );

    // A splitter heading north covers two tiles and feeds both.
    let mut splitter = at("splitter", 5, 6, North);
    splitter["position"] = json!({"x": 5.0, "y": 6.5});
    for x in [4, 5] {
        let entities = [belt(x, 5, North), splitter.clone(), belt(x, 4, North)];
        assert_eq!(first(&entities), [Variant::BeltStraight(North)]);
    }

    let entrance = underground(5, 5, South, "input");
    assert_eq!(first(&[entrance]), [Variant::UndergroundIn(South)]);
    let exit = underground(5, 5, South, "output");
    assert_eq!(first(&[exit]), [Variant::UndergroundOut(South)]);
}

/// The pipe picture of a pipe with pipes on these sides.
fn pipe(sides: &[Facing]) -> (Links, &'static str) {
    let mut entities = vec![at("pipe", 5, 5, North)];
    entities.extend(sides.iter().map(|side| {
        let (dx, dy) = side.step();
        at("pipe", 5 + dx, 5 + dy, North)
    }));
    match first(&entities)[..] {
        [Variant::Pipe(links)] => (links, links.picture_name()),
        ref other => panic!("not a pipe: {other:?}"),
    }
}

#[test]
fn pipes_take_the_shape_of_their_neighbours() {
    for (sides, name) in [
        (&[][..], "straight_vertical_single"),
        (&[North, South], "straight_vertical"),
        (&[East, West], "straight_horizontal"),
        (&[North, East], "corner_up_right"),
        (&[South, West], "corner_down_left"),
        (&[North, East, West], "t_up"),
        (&[North, South, East], "t_right"),
        (&[North, East, South, West], "cross"),
        (&[North], "ending_up"),
        (&[West], "ending_left"),
    ] {
        assert_eq!(pipe(sides), (Links::new(sides), name));
    }
}

#[test]
fn pipes_to_ground_connect_only_where_they_face() {
    // North of the pipe, open end south: facing it. East of it, open end north: not.
    let entities = [
        at("pipe", 5, 5, North),
        at("pipe-to-ground", 5, 4, South),
        at("pipe-to-ground", 6, 5, North),
    ];
    assert_eq!(first(&entities), [Variant::Pipe(Links::new(&[North]))]);
}

fn definition(kind: &str, graphics: Value) -> Definition {
    serde_json::from_value(json!({"name": kind, "type": kind, "graphics": graphics})).unwrap()
}

/// The sheet row (from 1) each belt variant is cut from.
fn rows(set: Value) -> impl Fn(Variant) -> u32 {
    let planned = plan(&definition(BELT, json!({"belt_animation_set": set})));
    assert_eq!(planned.len(), 20);
    move |variant| {
        let (_, layers) = planned.iter().find(|(v, _)| *v == variant).unwrap();
        assert_eq!(layers[0].x, 0);
        layers[0].y / layers[0].height + 1
    }
}

#[test]
fn belt_rows_have_defaults_and_overrides() {
    let sheet = json!({"filename": "belt", "size": 128, "scale": 0.5, "frame_count": 16, "direction_count": 20});
    let row = rows(json!({"animation_set": sheet.clone()}));
    assert_eq!(
        [East, West, North, South].map(|f| row(Variant::BeltStraight(f))),
        [1, 2, 3, 4]
    );
    let corners = [
        (West, North),
        (South, East),
        (East, North),
        (South, West),
        (North, East),
        (West, South),
        (North, West),
        (East, South),
    ];
    assert_eq!(
        corners.map(|(from, to)| row(Variant::BeltCurve { from, to })),
        [5, 6, 7, 8, 9, 10, 11, 12]
    );
    assert_eq!(
        [South, West, North, East].map(|f| row(Variant::BeltStart(f))),
        [13, 15, 17, 19]
    );
    assert_eq!(
        [South, West, North, East].map(|f| row(Variant::BeltEnd(f))),
        [14, 16, 18, 20]
    );

    let row = rows(
        json!({"animation_set": sheet, "east_index": 21, "south_to_west_index": 2,
        "ending_north_index": 30}),
    );
    assert_eq!(row(Variant::BeltStraight(East)), 21);
    assert_eq!(row(Variant::BeltCurve { from: North, to: West }), 2);
    assert_eq!(row(Variant::BeltEnd(North)), 30);
    assert_eq!(row(Variant::BeltStraight(West)), 2);
}

#[test]
fn a_block_of_corners_draws_the_arcs_between_its_sides() {
    let sheet = json!({"filename": "belt", "size": 128, "frame_count": 16, "direction_count": 20});
    let row = rows(json!({"animation_set": sheet}));
    // Items enter by the east side and leave by the north side: "east_to_north" is row 5.
    // Top-left: from the top, to the right. Top-right: from the left, down.
    // Bottom-left: from the top, to the left. Bottom-right: from the right, down.
    let block = [(South, East), (East, South), (South, West), (West, South)];
    assert_eq!(
        block.map(|(from, to)| row(Variant::BeltCurve { from, to })),
        [6, 12, 8, 10]
    );
}

#[test]
fn underground_hoods_face_against_travel() {
    let belt = json!({"animation_set": {"filename": "belt", "size": 64, "direction_count": 20}});
    let sides = |name: &str| {
        json!({"north": {"filename": format!("{name}_n"), "size": 8},
               "east": {"filename": format!("{name}_e"), "size": 8},
               "south": {"filename": format!("{name}_s"), "size": 8},
               "west": {"filename": format!("{name}_w"), "size": 8}})
    };
    let structure = json!({"direction_in": sides("in"), "direction_out": sides("out")});
    let graphics = json!({"belt_animation_set": belt, "structure": structure});
    let planned = plan(&definition("underground-belt", graphics));
    assert_eq!(planned.len(), 8);
    let names = |variant: Variant| -> Vec<String> {
        let (_, layers) = planned.iter().find(|(v, _)| *v == variant).unwrap();
        layers.iter().map(|l| l.filename.clone()).collect()
    };
    for (facing, front, back) in [(East, "e", "w"), (West, "w", "e"), (North, "n", "s"), (South, "s", "n")] {
        assert_eq!(
            names(Variant::UndergroundIn(facing)),
            ["belt".to_string(), format!("in_{front}")]
        );
        assert_eq!(
            names(Variant::UndergroundOut(facing)),
            ["belt".to_string(), format!("out_{back}")]
        );
    }
    // The belt under the hood still runs in the direction of travel.
    let (_, layers) = planned
        .iter()
        .find(|(v, _)| *v == Variant::UndergroundIn(East))
        .unwrap();
    assert_eq!(layers[0].y / layers[0].height, 0);
    let (_, layers) = planned
        .iter()
        .find(|(v, _)| *v == Variant::UndergroundIn(North))
        .unwrap();
    assert_eq!(layers[0].y / layers[0].height, 2);
}

#[test]
fn a_splitter_lies_on_two_belts() {
    let set = json!({"animation_set": {"filename": "belt", "size": 64, "direction_count": 20}});
    let structure = json!({"north": {"filename": "n", "size": 8}, "east": {"filename": "e", "size": 8}});
    let graphics = json!({"belt_animation_set": set, "structure": structure});
    let planned = plan(&definition("splitter", graphics));
    let (variant, layers) = &planned[1];
    assert_eq!(*variant, Variant::Facing(East));
    let found: Vec<(&str, [f64; 2])> = layers.iter().map(|l| (l.filename.as_str(), l.shift)).collect();
    assert_eq!(found, [("belt", [0.0, -0.5]), ("belt", [0.0, 0.5]), ("e", [0.0, 0.0])]);
}
