//! Drawing belts on a plan and reading them back as a graph.

use std::collections::BTreeMap;

use super::connect::connected_ports;
use super::draw::TileState;
use super::graph::{BeltGraph, Entry, Side};
use super::path::{End, l_path, path_between};
use super::piece::{Origin, planned_pieces};
use crate::geometry::{BoundingBox, CHUNK_SIZE, ChunkPosition, Position, TilePosition};
use crate::plan::block::{Block, BlockId, Flow, Port, PortKind};
use crate::plan::{
    LinkTarget, NewEntity, Plan, PlanDirection, PlanError, PlanId, PlanLink, PortRef, Priority, Settings, Site,
    UndergroundKind,
};
use crate::snapshot::{Chunk, EntityPrototype, MapSnapshot, Surface, TileId, TilePrototype, TileRun};

fn at(x: i32, y: i32) -> TilePosition {
    TilePosition::new(x, y)
}

/// `name`, type, size, belt speed and underground reach. Sorted by name.
type Proto = (&'static str, &'static str, (u32, u32), f64, Option<u32>);

const PROTOTYPES: [Proto; 5] = [
    ("belt", "transport-belt", (1, 1), 0.03125, None),
    ("fast-belt", "transport-belt", (1, 1), 0.0625, None),
    ("fast-splitter", "splitter", (2, 1), 0.0625, None),
    ("splitter", "splitter", (2, 1), 0.03125, None),
    ("underground", "underground-belt", (1, 1), 0.03125, Some(5)),
];

/// Grass on the chunk 0,0 and nothing charted around it.
fn map() -> MapSnapshot {
    let prototypes = PROTOTYPES
        .iter()
        .map(
            |&(name, kind, (tile_width, tile_height), speed, reach)| EntityPrototype {
                name: name.into(),
                kind: kind.into(),
                tile_width,
                tile_height,
                collision_box: BoundingBox::default(),
                map_color: None,
                belt_speed: Some(speed),
                inserter: None,
                max_underground_distance: reach,
                beacon: None,
                pole: None,
                electric: false,
            },
        )
        .collect();
    let tiles = vec![TilePrototype {
        name: "grass".into(),
        map_color: None,
    }];
    let chunk = Chunk {
        position: ChunkPosition::new(0, 0),
        tiles: vec![TileRun {
            tile: TileId(0),
            count: (CHUNK_SIZE * CHUNK_SIZE) as u16,
        }],
        entities: 0..0,
    };
    let surface = Surface {
        game_index: 1,
        name: "nauvis".into(),
        label: "Nauvis".into(),
        zone: None,
        chunks: vec![chunk],
        entities: Vec::new(),
    };
    MapSnapshot::new(BTreeMap::new(), vec![surface], prototypes, tiles)
}

fn underground(kind: UndergroundKind) -> Option<Settings> {
    Some(Settings::Underground { kind })
}

fn site(map: &MapSnapshot) -> Site<'_> {
    Site {
        surface: "nauvis",
        map: Some(map),
    }
}

fn entry(name: &str, size: (u32, u32), tile: TilePosition, direction: PlanDirection) -> NewEntity {
    NewEntity {
        name: name.into(),
        size,
        position: tile,
        direction,
        recipe: None,
        settings: Settings::for_kind(match name {
            "underground" => "underground-belt",
            "splitter" | "fast-splitter" => "splitter",
            _ => "transport-belt",
        }),
    }
}

/// A one tile entity planned.
fn put(plan: &mut Plan, site: Site<'_>, name: &str, tile: TilePosition, direction: PlanDirection) -> PlanId {
    plan.place(site, entry(name, (1, 1), tile, direction)).unwrap()
}

fn graph_of(plan: &Plan, map: &MapSnapshot) -> BeltGraph {
    let found = plan.surfaces.get("nauvis");
    let ports = found.map(|surface| surface.belt_ports.clone()).unwrap_or_default();
    let pieces = planned_pieces(map, plan.entities("nauvis"));
    BeltGraph::build(pieces, &ports)
}

#[test]
fn a_path_is_placed_and_blocked_tiles_are_counted() {
    let snapshot = map();
    let site = site(&snapshot);
    let mut plan = Plan::default();
    let path = l_path(at(29, 0), at(34, 0));
    let drawn = plan.place_belt_path(site, "belt", &path, None, None).unwrap();
    // The chunk ends at x = 31; the three tiles after it are not charted.
    assert_eq!((drawn.placed.len(), drawn.blocked, drawn.joined), (3, 3, 0));
    assert_eq!(drawn.message().as_deref(), Some("3 tiles blocked"));
    assert_eq!(plan.entities("nauvis").len(), 3);
    let east = plan
        .entities("nauvis")
        .iter()
        .all(|b| b.direction == PlanDirection::East);
    assert!(east);
    let step = l_path(at(40, 0), at(40, 0))[0];
    let state = plan.belt_tile_state(site, "belt", &step);
    assert_eq!(state, TileState::Blocked);
    let step = l_path(at(1, 1), at(1, 1))[0];
    let state = plan.belt_tile_state(site, "belt", &step);
    assert_eq!(state, TileState::Free);
    let unknown = plan.place_belt_path(site, "no-such", &path, None, None);
    assert_eq!(unknown, Err(PlanError::Unknown));
}

#[test]
fn a_path_joins_a_planned_belt() {
    let snapshot = map();
    let site = site(&snapshot);
    let mut plan = Plan::default();
    put(&mut plan, site, "belt", at(3, 0), PlanDirection::East);
    let path = l_path(at(0, 0), at(3, 0));
    let drawn = plan.place_belt_path(site, "belt", &path, None, None).unwrap();
    assert_eq!((drawn.placed.len(), drawn.joined, drawn.blocked), (3, 1, 0));
    assert_eq!(drawn.message(), None);
    let graph = graph_of(&plan, &snapshot);
    let first = graph.node_at(at(0, 0)).unwrap();
    assert_eq!(graph.line(first).len(), 4);
    let speed = graph.node(first).map(|node| node.piece.speed);
    assert_eq!(speed, Some(15.0));
}

#[test]
fn a_belt_of_another_tier_is_in_the_way() {
    let snapshot = map();
    let site = site(&snapshot);
    let mut plan = Plan::default();
    put(&mut plan, site, "fast-belt", at(1, 0), PlanDirection::East);
    let path = l_path(at(0, 0), at(2, 0));
    let drawn = plan.place_belt_path(site, "belt", &path, None, None).unwrap();
    assert_eq!((drawn.placed.len(), drawn.blocked), (2, 1));
}

#[test]
fn underground_output_snaps_within_reach() {
    let snapshot = map();
    let site = site(&snapshot);
    let mut plan = Plan::default();
    let point = Position::new(2.5, 2.5);
    let input = NewEntity::at(site, "underground", point, PlanDirection::East).unwrap();
    assert_eq!(input.settings, underground(UndergroundKind::Input));
    let input = plan.place(site, input).unwrap();
    // A point off the line is projected on it; one behind gives the next tile.
    let output = plan.place_underground_output(site, input, at(5, 9)).unwrap();
    let placed = plan.entity("nauvis", output).unwrap();
    let spot = (placed.position, placed.direction);
    assert_eq!(spot, (at(5, 2), PlanDirection::East));
    assert_eq!(placed.settings, underground(UndergroundKind::Output));
    let second = plan.place_underground_output(site, input, at(0, 2)).unwrap();
    assert_eq!(plan.entity("nauvis", second).unwrap().position, at(3, 2));
    let error = plan.place_underground_output(site, input, at(8, 2)).unwrap_err();
    assert_eq!(error.to_string(), "Too far: max 5 tiles");
    // Only an input takes an output.
    let refused = plan.place_underground_output(site, output, at(6, 2));
    assert_eq!(refused, Err(PlanError::Unknown));
    let graph = graph_of(&plan, &snapshot);
    let from = graph.node_of(Origin::Planned(input)).unwrap();
    let tunnel = graph.successors(from).iter().find(|edge| edge.entry == Entry::Tunnel);
    // The nearest output is the one at 3,2.
    let paired = graph.node_of(Origin::Planned(second));
    assert_eq!(tunnel.map(|edge| edge.to), paired);
}

#[test]
fn a_splitter_replaces_the_belt_with_the_tier_s_own() {
    let snapshot = map();
    let site = site(&snapshot);
    let mut plan = Plan::default();
    let cases = [
        (PlanDirection::North, (4, 4)),
        (PlanDirection::East, (4, 4)),
        (PlanDirection::South, (3, 4)),
        (PlanDirection::West, (4, 3)),
    ];
    for (direction, corner) in cases {
        let belt = put(&mut plan, site, "belt", at(4, 4), direction);
        let splitter = plan.splitter_on_belt(site, belt).unwrap();
        let placed = plan.entity("nauvis", splitter).unwrap();
        assert_eq!(placed.name, "splitter");
        assert_eq!(placed.position, at(corner.0, corner.1), "{direction:?}");
        assert_eq!(placed.settings, Some(Settings::splitter()));
        // Ids are reused, so count what is left instead of looking the belt up.
        assert_eq!(plan.entities("nauvis").len(), 1);
        // The belt's tile is the splitter's left one.
        let graph = graph_of(&plan, &snapshot);
        let node = graph.node_at(at(4, 4)).unwrap();
        let piece = &graph.node(node).unwrap().piece;
        let side = super::graph::side_of(piece, at(4, 4));
        assert_eq!(side, Side::Left, "{direction:?}");
        plan.delete("nauvis", &[splitter]).unwrap();
    }
    let fast = put(&mut plan, site, "fast-belt", at(4, 4), PlanDirection::North);
    let splitter = plan.splitter_on_belt(site, fast).unwrap();
    let name = &plan.entity("nauvis", splitter).unwrap().name;
    assert_eq!(name, "fast-splitter");
}

#[test]
fn settings_are_set_and_a_filter_takes_a_side() {
    let snapshot = map();
    let site = site(&snapshot);
    let mut plan = Plan::default();
    let belt = put(&mut plan, site, "belt", at(4, 4), PlanDirection::North);
    let splitter = plan.splitter_on_belt(site, belt).unwrap();
    let splitter_with = |output_priority| Settings::Splitter {
        input_priority: Priority::Right,
        output_priority,
        filter: Some("iron-plate".into()),
    };
    let wanted = splitter_with(Priority::None);
    plan.set_settings("nauvis", splitter, Some(wanted)).unwrap();
    let got = plan.entity("nauvis", splitter).unwrap().settings.clone();
    assert_eq!(got, Some(splitter_with(Priority::Left)));
    let graph = graph_of(&plan, &snapshot);
    let node = graph.node_at(at(4, 4)).unwrap();
    let piece = &graph.node(node).unwrap().piece;
    assert_eq!(piece.filter.as_deref(), Some("iron-plate"));
    let result = plan.set_settings("nauvis", PlanId(99), None);
    assert_eq!(result, Err(PlanError::Unknown));
}

fn two_blocks(plan: &mut Plan) -> (PortRef, PortRef) {
    let port = |kind| Port {
        kind,
        flow: Flow::item("iron-plate"),
        slot: None,
    };
    let block = |id, kind| Block {
        id: BlockId(id),
        name: "b".into(),
        // A member that outlives the belt deleted below, so the block stays.
        members: vec![PlanId(3)],
        recipe: None,
        machine: None,
        graph_node: None,
        ports: vec![port(kind)],
    };
    let surface = plan.surfaces.entry("nauvis".into()).or_default();
    surface.blocks.push(block(1, PortKind::Output));
    surface.blocks.push(block(2, PortKind::Input));
    let out = PortRef {
        block: BlockId(1),
        port: 0,
    };
    let into = PortRef {
        block: BlockId(2),
        port: 0,
    };
    surface.links.push(PlanLink {
        from: out,
        to: LinkTarget::Port(into),
    });
    (out, into)
}

#[test]
fn a_belt_between_two_ports_replaces_the_link() {
    let snapshot = map();
    let site = site(&snapshot);
    let mut plan = Plan::default();
    let (out, into) = two_blocks(&mut plan);
    // Out of a port on 2,5 (block to its west), into one on 9,5 (block to its east).
    let start = End::port(at(2, 5), PlanDirection::West);
    let end = End::port(at(9, 5), PlanDirection::East);
    let path = path_between(start, end);
    assert_eq!(path.len(), 8);
    let drawn = plan.place_belt_path(site, "belt", &path, Some(out), Some(into));
    drawn.unwrap();
    assert_eq!(plan.surfaces["nauvis"].belt_ports.len(), 2);
    let graph = graph_of(&plan, &snapshot);
    let pairs = connected_ports(&graph);
    assert_eq!(pairs, [(out, into)]);
    assert_eq!(plan.replace_links_by_belts("nauvis", &pairs), 1);
    assert!(plan.links("nauvis").is_empty());

    // Deleting a belt forgets its port connection.
    let first = plan.belt_at("nauvis", at(2, 5), "belt").unwrap();
    plan.delete("nauvis", &[first]).unwrap();
    assert_eq!(plan.surfaces["nauvis"].belt_ports.len(), 1);
    let kept = plan.surfaces["nauvis"].belt_ports[0];
    assert_eq!(kept.port, into);
}
