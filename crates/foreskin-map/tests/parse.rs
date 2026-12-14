mod common;

use common::{TempDir, fixture};
use foreskin_map::geometry::{ChunkPosition, Direction, Position, TilePosition, TileRect};
use foreskin_map::reader::{MapReadError, parse_export};
use foreskin_map::snapshot::{
    Color, EntityDetails, MapSnapshot, Priority, SurfaceGroup, SurfaceId, UndergroundKind, Zone,
};

const NAUVIS: SurfaceId = SurfaceId(0);

fn snapshot() -> MapSnapshot {
    parse_export(&fixture()).unwrap()
}

fn rect(min: (i32, i32), max: (i32, i32)) -> TileRect {
    TileRect::new(TilePosition::new(min.0, min.1), TilePosition::new(max.0, max.1))
}

/// Names and details of the entities of the first surface, in snapshot order.
fn entities(map: &MapSnapshot) -> Vec<(&str, Position, Direction, EntityDetails)> {
    map.surfaces[0]
        .entities
        .iter()
        .map(|e| {
            let name = map.prototype(e.prototype).unwrap().name.as_str();
            (name, e.position, e.direction, e.details.clone())
        })
        .collect()
}

#[test]
fn the_fixture_parses_into_the_model() {
    let map = snapshot();
    assert_eq!(map.game_version(), Some("2.0.60"));
    assert_eq!(map.mods.len(), 2, "the reader's own mod is left out");
    assert_eq!(map.surfaces.len(), 1);

    let surface = map.surface(NAUVIS).unwrap();
    assert_eq!(surface.game_index, 4);
    assert_eq!(surface.name, "nauvis");
    assert_eq!(surface.label, "Nauvis");
    let zone = Zone {
        name: "Nauvis".into(),
        kind: "planet".into(),
        index: 3,
        parent_index: Some(2),
        parent_name: Some("Calidus".into()),
    };
    assert_eq!(surface.zone, Some(zone));
    let group = SurfaceGroup {
        parent: Some("Calidus"),
        surfaces: vec![NAUVIS],
    };
    assert_eq!(map.surface_groups(), vec![group]);

    let splitter = |input_priority, output_priority, filter: Option<&str>| EntityDetails::Splitter {
        input_priority,
        output_priority,
        filter: filter.map(String::from),
    };
    let underground = |kind| EntityDetails::UndergroundBelt { kind };
    let at = Position::new;
    let expected = vec![
        ("transport-belt", at(0.5, 0.5), Direction::EAST, EntityDetails::Plain),
        (
            "splitter",
            at(3.0, 1.5),
            Direction::NORTH,
            splitter(Priority::Left, Priority::Right, Some("iron-plate")),
        ),
        (
            "underground-belt",
            at(5.5, 3.5),
            Direction::EAST,
            underground(UndergroundKind::Input),
        ),
        (
            "underground-belt",
            at(9.5, 3.5),
            Direction::EAST,
            underground(UndergroundKind::Output),
        ),
        (
            "inserter",
            at(11.5, 5.5),
            Direction::SOUTH,
            EntityDetails::Inserter {
                pickup: at(11.5, 6.5),
                drop: at(11.5, 4.3),
                stack_size_override: 2,
            },
        ),
        (
            "assembling-machine-1",
            at(14.5, 8.5),
            Direction::NORTH,
            EntityDetails::Crafter {
                recipe: "iron-gear-wheel".into(),
            },
        ),
        (
            "iron-ore",
            at(20.5, 20.5),
            Direction::NORTH,
            EntityDetails::Resource { amount: 1500 },
        ),
        (
            "splitter",
            at(32.0, 10.5),
            Direction::NORTH,
            splitter(Priority::None, Priority::None, None),
        ),
    ];
    assert_eq!(entities(&map), expected);
}

#[test]
fn prototypes_are_looked_up_by_name() {
    let map = snapshot();
    let prototype = |name| map.prototype(map.prototype_id(name).unwrap()).unwrap();
    assert_eq!(prototype("transport-belt").belt_speed, Some(0.03125));
    assert_eq!(prototype("underground-belt").max_underground_distance, Some(5));
    let inserter = prototype("inserter").inserter.unwrap();
    assert_eq!(inserter.rotation_speed, 0.014);
    assert_eq!(inserter.extension_speed, 0.035);
    assert!(!inserter.bulk);
    assert_eq!(inserter.pickup_offset, Position::new(0.0, -1.0));
    assert_eq!(inserter.drop_offset, Position::new(0.0, 1.19921875));
    let machine = prototype("assembling-machine-1");
    assert_eq!((machine.tile_width, machine.tile_height), (3, 3));
    assert_eq!(machine.kind, "assembling-machine");
    assert_eq!(machine.collision_box.left_top, Position::new(-1.2, -1.2));
    let color = |r, g, b| Some(Color { r, g, b, a: 255 });
    assert_eq!(machine.map_color, color(0, 93, 148));
    assert_eq!(prototype("transport-belt").map_color, color(255, 204, 0));
    assert_eq!(map.prototype_id("nothing"), None);
}

#[test]
fn beacon_pole_and_electric_facts_are_read() {
    let map = snapshot();
    let prototype = |name| map.prototype(map.prototype_id(name).unwrap()).unwrap();
    let beacon = prototype("beacon").beacon.unwrap();
    assert_eq!(beacon.supply_area_distance, 3.0);
    assert_eq!(beacon.module_slots, 2);
    assert_eq!(beacon.distribution_effectivity, 1.5);
    assert_eq!(prototype("se-beacon-3").beacon.unwrap().supply_area_distance, 18.0);
    let pole = prototype("substation").pole.unwrap();
    assert_eq!((pole.supply_area_distance, pole.max_wire_distance), (9.0, 18.0));
    assert!(prototype("substation").beacon.is_none());
    assert!(prototype("assembling-machine-1").electric);
    let belt = prototype("transport-belt");
    assert!(!belt.electric);
    assert!(belt.beacon.is_none() && belt.pole.is_none());
}

#[test]
fn run_length_encoded_tiles_decode() {
    let map = snapshot();
    let name = |x, y| map.tile_at(NAUVIS, TilePosition::new(x, y)).map(|t| t.name.as_str());
    assert_eq!(name(0, 0), Some("grass-1"));
    assert_eq!(name(31, 0), Some("grass-1"));
    assert_eq!(name(0, 1), Some("water"));
    assert_eq!(name(1, 1), Some("water"));
    assert_eq!(name(2, 1), Some("grass-1"));
    assert_eq!(name(31, 31), Some("grass-1"));
    assert_eq!(name(32, 0), Some("landfill"));
    assert_eq!(name(62, 31), Some("landfill"));
    assert_eq!(name(63, 31), Some("water"));
    assert_eq!(name(64, 0), None);
    assert_eq!(name(-1, 0), None);

    let chunk = map.surfaces[0].chunk(ChunkPosition::new(0, 0)).unwrap();
    let tiles = chunk.decode_tiles();
    assert_eq!(tiles.len(), 1024);
    assert_eq!(chunk.tile_at_index(32), Some(tiles[32]));
    assert_eq!(chunk.tile_at_index(1024), None);
}

#[test]
fn an_entity_on_a_chunk_border_appears_once() {
    let map = snapshot();
    let surface = map.surface(NAUVIS).unwrap();
    let border = Position::new(32.0, 10.5);
    assert_eq!(surface.entities.iter().filter(|e| e.position == border).count(), 1);
    let chunk = surface.chunk(ChunkPosition::new(1, 0)).unwrap();
    assert_eq!(chunk.entities.len(), 1);
    assert_eq!(surface.entities[chunk.entities.start as usize].position, border);
}

/// Names of the entities of the first surface found in a rectangle.
fn names_in(map: &MapSnapshot, area: TileRect) -> Vec<&str> {
    map.entities_in(NAUVIS, area)
        .into_iter()
        .map(|(_, e)| map.prototype(e.prototype).unwrap().name.as_str())
        .collect()
}

#[test]
fn entities_in_a_rectangle_are_those_overlapping_it() {
    let map = snapshot();
    let names = |min, max| names_in(&map, rect(min, max));
    // The corner of the 3x3 machine, whose centre is outside.
    assert_eq!(names((15, 9), (16, 10)), ["assembling-machine-1"]);
    // The west half of the splitter that belongs to the next chunk.
    assert_eq!(names((31, 10), (32, 11)), ["splitter"]);
    assert_eq!(names((0, 0), (1, 1)), ["transport-belt"]);
    assert!(names((25, 25), (30, 30)).is_empty());
    assert!(names((0, 0), (0, 0)).is_empty());
    assert_eq!(names((-1000, -1000), (1000, 1000)).len(), 8);
    assert!(map.entities_in(SurfaceId(1), rect((0, 0), (1, 1))).is_empty());
}

#[test]
fn surfaces_are_labelled_by_platform_or_name() {
    let tree = TempDir::new("labels");
    let index = r#"{"mods":{"base":"2.0.60"},"surfaces":[
        {"index":2,"name":"platform-1","platform_name":"Hauler","tiles":["space"]},
        {"index":1,"name":"nauvis","tiles":["space"]}]}"#;
    tree.write("index.json", index);
    let chunk = r#"{"x":-1,"y":-1,"tiles":[[0,1024]]}"#;
    tree.write("surface-1.jsonl", chunk);
    tree.write("surface-2.jsonl", chunk);
    let map = parse_export(&tree.join("")).unwrap();
    let labels: Vec<&str> = map.surfaces.iter().map(|s| s.label.as_str()).collect();
    assert_eq!(labels, ["nauvis", "Hauler"]);
    assert_eq!(map.surface_groups().len(), 1);
    let tile = map.tile_at(NAUVIS, TilePosition::new(-1, -1)).unwrap();
    assert_eq!((tile.name.as_str(), tile.map_color), ("space", None));
}

#[test]
fn nothing_charted_is_an_empty_map() {
    let tree = TempDir::new("empty");
    tree.write("index.json", r#"{"mods":{"base":"2.0.60"},"entities":{},"tiles":{}}"#);
    assert!(parse_export(&tree.join("")).unwrap().surfaces.is_empty());
}

#[test]
fn a_broken_export_fails() {
    let tree = TempDir::new("broken");
    let failed = || matches!(parse_export(&tree.join("")), Err(MapReadError::Failed(_)));
    assert!(failed(), "no index.json");
    tree.write(
        "index.json",
        r#"{"mods":{},"surfaces":[{"index":1,"name":"a","tiles":["t"]}]}"#,
    );
    assert!(failed(), "no surface file");
    tree.write("surface-1.jsonl", r#"{"x":0,"y":0,"tiles":[[0,1023]]}"#);
    assert!(failed(), "too few tiles");
}
