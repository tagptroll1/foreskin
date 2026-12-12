use super::*;
use crate::belts::piece::ITEMS_PER_SPEED;
use crate::belts::{BeltGraph, Kind, NodeId, Origin, Piece};
use crate::geometry::TilePosition;
use crate::plan::{Footprint, PlanDirection, PlanId, Priority};

const YELLOW: f64 = 0.03125;
const RED: f64 = 0.0625;

fn piece(id: u32, kind: Kind, tile: (i32, i32), direction: PlanDirection, belt_speed: f64) -> Piece {
    let size = if kind == Kind::Splitter { (2, 1) } else { (1, 1) };
    Piece {
        origin: Origin::Planned(PlanId(id)),
        kind,
        footprint: Footprint::new(TilePosition::new(tile.0, tile.1), size, direction),
        direction,
        tier: (belt_speed * 1e6) as u64,
        speed: belt_speed * ITEMS_PER_SPEED,
        max_distance: 5,
        input_priority: Priority::None,
        output_priority: Priority::None,
        filter: None,
    }
}

pub(super) fn belt(id: u32, x: i32, y: i32, direction: PlanDirection) -> Piece {
    piece(id, Kind::Belt, (x, y), direction, YELLOW)
}

fn splitter(id: u32, x: i32, y: i32) -> Piece {
    piece(id, Kind::Splitter, (x, y), PlanDirection::East, YELLOW)
}

pub(super) fn id_of(graph: &BeltGraph, id: u32) -> NodeId {
    graph.node_of(Origin::Planned(PlanId(id))).unwrap()
}

pub(super) fn supply(graph: &BeltGraph, id: u32, item: &str, rate: f64) -> Supply {
    Supply {
        node: id_of(graph, id),
        item: item.into(),
        rate,
    }
}

pub(super) fn demand(graph: &BeltGraph, id: u32, item: &str, rate: Option<f64>) -> Demand {
    Demand {
        node: id_of(graph, id),
        item: Some(item.into()),
        rate,
    }
}

pub(super) fn near(found: f64, wanted: f64) {
    assert!((found - wanted).abs() < 1e-6, "{found} is not {wanted}");
}

/// Belt 1 feeds the left input of an east splitter 10 at 1,0; belts 2 (left) and 3 (right)
/// take its outputs.
fn split_layout(splitter: Piece) -> BeltGraph {
    use PlanDirection::East;
    BeltGraph::build(
        vec![belt(1, 0, 0, East), splitter, belt(2, 2, 0, East), belt(3, 2, 1, East)],
        &[],
    )
}

pub(super) fn solved(graph: &BeltGraph, supplies: &[Supply], demands: &[Demand]) -> FlowResult {
    let result = solve(graph, supplies, demands);
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    result
}

#[test]
fn splitter_backtracks_when_one_side_takes_less() {
    let graph = split_layout(splitter(10, 1, 0));
    let result = solved(
        &graph,
        &[supply(&graph, 1, "iron-plate", 15.0)],
        &[
            demand(&graph, 2, "iron-plate", Some(5.0)),
            demand(&graph, 3, "iron-plate", None),
        ],
    );
    let at = |id| result.node(id_of(&graph, id)).unwrap();
    near(at(2).item("iron-plate"), 5.0);
    near(at(3).item("iron-plate"), 10.0);
    near(at(10).splitter_out[0], 5.0);
    near(at(10).splitter_out[1], 10.0);
    near(at(10).splitter_in[0], 15.0);
    near(result.supplies[0].backed_up, 0.0);
    near(result.demands[0].delivered, 5.0);
    near(result.demands[1].delivered, 10.0);
}

#[test]
fn unlimited_sides_split_evenly() {
    let graph = split_layout(splitter(10, 1, 0));
    let result = solved(
        &graph,
        &[supply(&graph, 1, "iron-plate", 15.0)],
        &[
            demand(&graph, 2, "iron-plate", None),
            demand(&graph, 3, "iron-plate", None),
        ],
    );
    near(result.node(id_of(&graph, 2)).unwrap().total(), 7.5);
    near(result.node(id_of(&graph, 3)).unwrap().total(), 7.5);
}

#[test]
fn both_sides_limited_back_up_the_supply() {
    let graph = split_layout(splitter(10, 1, 0));
    let result = solved(
        &graph,
        &[supply(&graph, 1, "iron-plate", 15.0)],
        &[
            demand(&graph, 2, "iron-plate", Some(5.0)),
            demand(&graph, 3, "iron-plate", Some(5.0)),
        ],
    );
    near(result.node(id_of(&graph, 2)).unwrap().total(), 5.0);
    near(result.node(id_of(&graph, 3)).unwrap().total(), 5.0);
    near(result.supplies[0].backed_up, 5.0);
    near(result.demands[0].unmet(), 0.0);
}

#[test]
fn output_priority_fills_its_side_first() {
    let mut priority = splitter(10, 1, 0);
    priority.output_priority = Priority::Right;
    let graph = split_layout(priority);
    let result = solved(
        &graph,
        &[supply(&graph, 1, "iron-plate", 15.0)],
        &[
            demand(&graph, 2, "iron-plate", None),
            demand(&graph, 3, "iron-plate", Some(10.0)),
        ],
    );
    near(result.node(id_of(&graph, 3)).unwrap().total(), 10.0);
    near(result.node(id_of(&graph, 2)).unwrap().total(), 5.0);
}

#[test]
fn filter_sends_its_item_to_its_side_only() {
    let mut filtered = splitter(10, 1, 0);
    filtered.output_priority = Priority::Left;
    filtered.filter = Some("iron-plate".into());
    let graph = split_layout(filtered);
    let result = solved(
        &graph,
        &[
            supply(&graph, 1, "iron-plate", 7.5),
            supply(&graph, 1, "copper-plate", 7.5),
        ],
        &[
            demand(&graph, 2, "iron-plate", Some(5.0)),
            demand(&graph, 3, "iron-plate", None),
            demand(&graph, 3, "copper-plate", None),
        ],
    );
    let left = result.node(id_of(&graph, 2)).unwrap();
    let right = result.node(id_of(&graph, 3)).unwrap();
    near(left.item("iron-plate"), 5.0);
    near(left.item("copper-plate"), 0.0);
    near(right.item("copper-plate"), 7.5);
    near(right.item("iron-plate"), 0.0);
    near(result.supplies[0].backed_up, 2.5);
    near(result.supplies[1].backed_up, 0.0);
}

#[test]
fn input_priority_serves_its_input_first() {
    use PlanDirection::East;
    let mut priority = splitter(10, 1, 0);
    priority.input_priority = Priority::Left;
    let graph = BeltGraph::build(
        vec![
            belt(1, 0, 0, East),
            belt(4, 0, 1, East),
            priority,
            belt(2, 2, 0, East),
            belt(3, 2, 1, East),
        ],
        &[],
    );
    let result = solved(
        &graph,
        &[
            supply(&graph, 1, "iron-plate", 15.0),
            supply(&graph, 4, "iron-plate", 15.0),
        ],
        &[
            demand(&graph, 2, "iron-plate", Some(10.0)),
            demand(&graph, 3, "iron-plate", Some(10.0)),
        ],
    );
    let node = result.node(id_of(&graph, 10)).unwrap();
    near(node.splitter_in[0], 15.0);
    near(node.splitter_in[1], 5.0);
    near(node.splitter_out[0], 10.0);
    near(node.splitter_out[1], 10.0);
}

#[test]
fn red_belt_into_yellow_is_capped() {
    use PlanDirection::East;
    let graph = BeltGraph::build(
        vec![
            piece(1, Kind::Belt, (0, 0), East, RED),
            piece(2, Kind::Belt, (1, 0), East, RED),
            belt(3, 2, 0, East),
        ],
        &[],
    );
    let result = solved(
        &graph,
        &[supply(&graph, 1, "iron-plate", 30.0)],
        &[demand(&graph, 3, "iron-plate", None)],
    );
    near(result.node(id_of(&graph, 3)).unwrap().total(), 15.0);
    near(result.node(id_of(&graph, 3)).unwrap().capacity, 15.0);
    near(result.node(id_of(&graph, 1)).unwrap().capacity, 30.0);
    near(result.supplies[0].backed_up, 15.0);
}

#[test]
fn chained_splitters_halve_again() {
    use PlanDirection::{East, South};
    // A at 1,0 gives 7.5 left (belt 2 into splitter B at 3,0) and 7.5 right (belt 3, a sink).
    let graph = BeltGraph::build(
        vec![
            belt(1, 0, 0, East),
            splitter(10, 1, 0),
            belt(2, 2, 0, East),
            belt(3, 2, 1, South),
            splitter(11, 3, 0),
            belt(4, 4, 0, East),
            belt(5, 4, 1, East),
        ],
        &[],
    );
    let result = solved(
        &graph,
        &[supply(&graph, 1, "iron-plate", 15.0)],
        &[
            demand(&graph, 3, "iron-plate", None),
            demand(&graph, 4, "iron-plate", None),
            demand(&graph, 5, "iron-plate", None),
        ],
    );
    let total = |id| result.node(id_of(&graph, id)).unwrap().total();
    near(total(3), 7.5);
    near(total(4), 3.75);
    near(total(5), 3.75);
    near(result.supplies[0].backed_up, 0.0);
}

#[test]
fn a_loop_is_an_error_and_other_belts_still_solve() {
    use PlanDirection::{East, North, South, West};
    let graph = BeltGraph::build(
        vec![
            belt(1, 0, 0, East),
            belt(2, 1, 0, South),
            belt(3, 1, 1, West),
            belt(4, 0, 1, North),
            belt(5, 10, 0, East),
            belt(6, 11, 0, East),
        ],
        &[],
    );
    let result = solve(
        &graph,
        &[
            supply(&graph, 1, "iron-plate", 5.0),
            supply(&graph, 5, "iron-plate", 5.0),
        ],
        &[demand(&graph, 6, "iron-plate", None)],
    );
    assert_eq!(result.errors.len(), 1);
    let FlowError::Loop { tile } = &result.errors[0];
    assert!((0..=1).contains(&tile.x) && (0..=1).contains(&tile.y));
    assert!(result.errors[0].to_string().starts_with("Belt loop at "));
    assert!(result.errors[0].to_string().ends_with(" is not supported"));
    near(result.node(id_of(&graph, 6)).unwrap().total(), 5.0);
    near(result.demands[0].delivered, 5.0);
}

#[test]
fn backed_up_is_counted_per_belt_network() {
    use PlanDirection::East;
    let graph = BeltGraph::build(
        vec![
            belt(1, 0, 0, East),
            belt(2, 1, 0, East),
            belt(3, 0, 5, East),
            belt(4, 1, 5, East),
        ],
        &[],
    );
    let result = solved(
        &graph,
        &[
            supply(&graph, 1, "iron-plate", 15.0),
            supply(&graph, 3, "iron-plate", 15.0),
        ],
        &[
            demand(&graph, 2, "iron-plate", None),
            demand(&graph, 4, "iron-plate", Some(0.0)),
        ],
    );
    near(result.supplies[0].backed_up, 0.0);
    near(result.supplies[1].backed_up, 15.0);
}

#[test]
fn shared_capacity_scales_the_items() {
    use PlanDirection::East;
    let graph = BeltGraph::build(vec![belt(1, 0, 0, East), belt(2, 1, 0, East)], &[]);
    let result = solved(
        &graph,
        &[supply(&graph, 1, "a", 15.0), supply(&graph, 1, "b", 15.0)],
        &[demand(&graph, 2, "a", None), demand(&graph, 2, "b", None)],
    );
    near(result.node(id_of(&graph, 2)).unwrap().total(), 15.0);
    near(result.node(id_of(&graph, 2)).unwrap().item("a"), 7.5);
}

#[test]
fn rates_are_shown_with_one_decimal() {
    assert_eq!(format_rate(12.5), "12.5");
    assert_eq!(format_rate(5.0), "5");
    assert_eq!(format_rate(3.75), "3.8");
    assert_eq!(format_rate(0.04), "0");
}
