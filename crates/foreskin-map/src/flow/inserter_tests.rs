use super::tests::{belt, demand, id_of, near, solved, supply};
use super::*;
use crate::belts::BeltGraph;
use crate::geometry::TilePosition;
use crate::inserter::PlacedInserter;
use crate::plan::block::Port;
use crate::plan::{Block, BlockId, Flow, Plan, PlanDirection, PlanId, PlanSurface, PlannedEntity, PortKind, PortRef};

const SURFACE: &str = "nauvis";
/// What a stone furnace needs of ore making iron plates: 1 ore per 3.2 s at crafting speed 1.
const ORE_PER_FURNACE: f64 = 0.3125;
const INSERTER: f64 = 0.857;

fn port(kind: PortKind, item: &str) -> Port {
    Port {
        kind,
        flow: Flow::item(item),
        slot: None,
    }
}

/// `count` furnaces of 2x2 side by side at y 2, ids 101.., in one block; the belt runs east along
/// y 0 above them.
fn furnace_row(count: u32) -> Plan {
    let mut surface = PlanSurface::default();
    for index in 0..count {
        surface.entities.push(PlannedEntity {
            id: PlanId(101 + index),
            name: "stone-furnace".into(),
            position: TilePosition::new(index as i32 * 2, 2),
            direction: PlanDirection::North,
            recipe: Some("iron-plate".into()),
            size: (2, 2),
            settings: None,
        });
    }
    surface.blocks.push(Block {
        id: BlockId(1),
        name: "Iron plate".into(),
        members: (0..count).map(|index| PlanId(101 + index)).collect(),
        recipe: Some("iron-plate".into()),
        machine: Some("stone-furnace".into()),
        graph_node: None,
        ports: vec![port(PortKind::Input, "iron-ore"), port(PortKind::Output, "iron-plate")],
    });
    let mut plan = Plan::default();
    plan.surfaces.insert(SURFACE.into(), surface);
    plan
}

fn belt_row(length: i32) -> BeltGraph {
    BeltGraph::build(
        (0..length)
            .map(|x| belt(x as u32 + 1, x, 0, PlanDirection::East))
            .collect(),
        &[],
    )
}

/// An inserter on y 1 above the furnace `index` and below the belt, taking from the belt.
fn feeder(index: i32, max: f64) -> PlacedInserter {
    PlacedInserter {
        id: PlanId(201 + index as u32),
        pickup: TilePosition::new(index * 2, 0),
        drop: TilePosition::new(index * 2, 2),
        max,
    }
}

fn port_rate(count: u32) -> impl Fn(PortRef) -> f64 {
    move |_| f64::from(count) * ORE_PER_FURNACE
}

#[test]
fn six_furnaces_fed_by_inserters_leave_the_rest_on_the_belt() {
    let plan = furnace_row(6);
    let graph = belt_row(12);
    let inserters: Vec<_> = (0..6).map(|index| feeder(index, INSERTER)).collect();
    let mut supplies = vec![supply(&graph, 1, "iron-ore", 15.0)];
    let given = inserter_flow(&graph, &plan, SURFACE, &inserters, &supplies, port_rate(6));
    let supply_offset = supplies.len();
    supplies.extend(given.supplies.clone());
    let mut demands = vec![demand(&graph, 12, "iron-ore", None)];
    let demand_offset = demands.len();
    demands.extend(given.demands.clone());

    let result = solved(&graph, &supplies, &demands);
    near(
        result.node(id_of(&graph, 12)).unwrap().item("iron-ore"),
        15.0 - 6.0 * ORE_PER_FURNACE,
    );
    near(15.0 - 6.0 * ORE_PER_FURNACE, 13.125);

    let reports = given.reports(&result, supply_offset, demand_offset);
    assert_eq!(reports.len(), 6);
    for report in reports {
        near(report.moved.unwrap(), ORE_PER_FURNACE);
        near(report.wanted.unwrap(), ORE_PER_FURNACE);
        near(report.max, INSERTER);
    }
    // The inserters serve all the furnaces: the input port has nothing left to ask a belt for.
    let input = PortRef {
        block: BlockId(1),
        port: 0,
    };
    near(given.served[&input], 1.0);
}

#[test]
fn an_inserter_on_the_tile_of_a_sink_still_gets_its_share() {
    let plan = furnace_row(1);
    // The belt ends in a sink on the tile the inserter takes from; the sink is listed first.
    let graph = belt_row(1);
    let rate = |_| ORE_PER_FURNACE;
    let supplies = [supply(&graph, 1, "iron-ore", 15.0)];
    let given = inserter_flow(&graph, &plan, SURFACE, &[feeder(0, INSERTER)], &supplies, rate);
    let mut all_supplies = supplies.to_vec();
    all_supplies.extend(given.supplies.clone());
    let mut demands = vec![demand(&graph, 1, "iron-ore", None)];
    demands.extend(given.demands.clone());
    let result = solved(&graph, &all_supplies, &demands);
    let report = given.reports(&result, 1, 1)[0];
    near(report.moved.unwrap(), ORE_PER_FURNACE);
    near(result.demands[0].delivered, 15.0 - ORE_PER_FURNACE);
}

#[test]
fn a_slow_inserter_moves_its_maximum_and_says_what_the_machine_wants() {
    let plan = furnace_row(1);
    let graph = belt_row(2);
    // 1 furnace at 3 ore/s is more than one inserter carries.
    let rate = |_| 3.0;
    let supplies = [supply(&graph, 1, "iron-ore", 15.0)];
    let given = inserter_flow(&graph, &plan, SURFACE, &[feeder(0, INSERTER)], &supplies, rate);
    let mut all_supplies = supplies.to_vec();
    all_supplies.extend(given.supplies.clone());
    let result = solved(&graph, &all_supplies, &given.demands);
    let report = given.reports(&result, 1, 0)[0];
    near(report.wanted.unwrap(), 3.0);
    near(report.moved.unwrap(), INSERTER);
}

#[test]
fn an_output_inserter_puts_the_product_on_the_belt_and_others_only_have_a_maximum() {
    let plan = furnace_row(2);
    let graph = belt_row(4);
    let out = PlacedInserter {
        id: PlanId(301),
        pickup: TilePosition::new(0, 2),
        drop: TilePosition::new(0, 0),
        max: INSERTER,
    };
    // Between two machines: no belt, no flow.
    let between = PlacedInserter {
        id: PlanId(302),
        pickup: TilePosition::new(1, 2),
        drop: TilePosition::new(2, 2),
        max: INSERTER,
    };
    let given = inserter_flow(&graph, &plan, SURFACE, &[out, between], &[], |_| 0.5);
    assert_eq!(given.supplies.len(), 1);
    assert_eq!(given.supplies[0].item, "iron-plate");
    // Two furnaces share the block's 0.5/s of output.
    near(given.supplies[0].rate, 0.25);
    let result = solved(&graph, &given.supplies, &[demand(&graph, 4, "iron-plate", None)]);
    let reports = given.reports(&result, 0, 0);
    near(reports[0].moved.unwrap(), 0.25);
    assert_eq!((reports[1].moved, reports[1].wanted), (None, None));
    near(reports[1].max, INSERTER);
}
