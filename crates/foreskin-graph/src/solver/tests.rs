//! `ForemanTest/SolverTest.cs`, plus the solver outcomes the C# comments describe.

use std::cell::RefCell;

use super::{ProductionSolver, SolveError};
use crate::test_util::{BuiltData, GraphBuilder, NodeSpec};

thread_local! {
    static LOGGED: RefCell<Vec<(log::Level, String)>> = const { RefCell::new(Vec::new()) };
}

/// Keeps the records of each test thread apart, as tests run in parallel.
struct CaptureLogger;

impl log::Log for CaptureLogger {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        LOGGED.with_borrow_mut(|logged| logged.push((record.level(), record.args().to_string())));
    }

    fn flush(&self) {}
}

/// The error lines this thread logs while running `run`.
fn logged_errors(run: impl FnOnce()) -> Vec<String> {
    static INSTALL: std::sync::Once = std::sync::Once::new();
    INSTALL.call_once(|| {
        log::set_logger(&CaptureLogger).expect("no other test logger");
        log::set_max_level(log::LevelFilter::Trace);
    });
    LOGGED.with_borrow_mut(Vec::clear);
    run();
    LOGGED.with_borrow_mut(|logged| {
        logged
            .drain(..)
            .filter(|(level, _)| *level == log::Level::Error)
            .map(|(_, line)| line)
            .collect()
    })
}

fn assert_close(expected: f64, actual: f64) {
    assert!((expected - actual).abs() <= 0.0001, "expected {expected}, got {actual}");
}

/// `BuiltData.Solve`, which also insists that every component has a solution.
fn solve(data: &mut BuiltData) {
    let errors = data.graph.optimize(&data.ctx.data);
    assert!(errors.is_empty(), "no solution: {}", errors[0].model);
}

fn only_error(errors: &[SolveError]) -> &SolveError {
    assert_eq!(errors.len(), 1);
    &errors[0]
}

#[test]
fn basic_solve() {
    let mut builder = GraphBuilder::new();
    let supply = builder.add(NodeSpec::supply("Plate"));
    let consumer = builder.add(NodeSpec::consumer("Plate").target(10.0));
    builder.link(&[supply, consumer]);
    let mut data = builder.build();
    solve(&mut data);
    assert_close(10.0, data.supply_rate("Plate").into());
}

#[test]
fn basic_recipe() {
    let mut builder = GraphBuilder::new();
    let ore = builder.add(NodeSpec::supply("Ore"));
    let recipe = builder.add(NodeSpec::recipe(None).input("Ore", 1.0).output("Plate", 1.0));
    let plate = builder.add(NodeSpec::consumer("Plate").target(10.0));
    builder.link(&[ore, recipe, plate]);
    let mut data = builder.build();
    solve(&mut data);
    assert_close(10.0, data.supply_rate("Ore").into());
}

#[test]
fn recipe_that_reduces_items() {
    let mut builder = GraphBuilder::new();
    let plate = builder.add(NodeSpec::supply("Plate"));
    let recipe = builder.add(NodeSpec::recipe(None).input("Plate", 5.0).output("Steel", 1.0));
    let steel = builder.add(NodeSpec::consumer("Steel").target(10.0));
    builder.link(&[plate, recipe, steel]);
    let mut data = builder.build();
    solve(&mut data);
    assert_close(50.0, data.supply_rate("Plate").into());
}

#[test]
fn recipe_that_multiplies_items() {
    let mut builder = GraphBuilder::new();
    let plate = builder.add(NodeSpec::supply("Plate"));
    let recipe = builder.add(NodeSpec::recipe(None).input("Plate", 1.0).output("Wire", 2.0));
    let wire = builder.add(NodeSpec::consumer("Wire").target(10.0));
    builder.link(&[plate, recipe, wire]);
    let mut data = builder.build();
    solve(&mut data);
    assert_close(5.0, data.supply_rate("Plate").into());
}

#[test]
fn recipe_with_uneven_input_output_ratio() {
    let mut builder = GraphBuilder::new();
    let plate = builder.add(NodeSpec::supply("Plate"));
    let recipe = builder.add(NodeSpec::recipe(None).input("Plate", 2.0).output("Wire", 3.0));
    let wire = builder.add(NodeSpec::consumer("Wire").target(12.0));
    builder.link(&[plate, recipe, wire]);
    let mut data = builder.build();
    solve(&mut data);
    assert_close(8.0, data.supply_rate("Plate").into());
}

#[test]
fn multiple_input() {
    let mut builder = GraphBuilder::new();
    let consumer = builder.add(NodeSpec::consumer("Plate").target(10.0));
    let first = builder.add(NodeSpec::supply("Plate"));
    let second = builder.add(NodeSpec::supply("Plate"));
    builder.link(&[first, consumer]);
    builder.link(&[second, consumer]);
    let mut data = builder.build();
    solve(&mut data);
    assert_close(10.0, data.supply_rate("Plate").into());
}

#[test]
fn multiple_output() {
    let mut builder = GraphBuilder::new();
    let supplier = builder.add(NodeSpec::supply("Plate"));
    let first = builder.add(NodeSpec::consumer("Plate").target(10.0));
    let second = builder.add(NodeSpec::consumer("Plate").target(5.0));
    builder.link(&[supplier, first]);
    builder.link(&[supplier, second]);
    let mut data = builder.build();
    solve(&mut data);
    assert_close(15.0, data.supply_rate("Plate").into());
}

#[test]
fn fixed_supply() {
    let mut builder = GraphBuilder::new();
    let supply = builder.add(NodeSpec::supply("Plate").target(10.0));
    let consumer = builder.add(NodeSpec::consumer("Plate"));
    builder.link(&[supply, consumer]);
    let mut data = builder.build();
    solve(&mut data);
    assert_close(10.0, data.consumed_rate("Plate").into());
}

#[test]
fn fixed_recipe() {
    let mut builder = GraphBuilder::new();
    let ore = builder.add(NodeSpec::supply("Ore"));
    let recipe = builder.add(
        NodeSpec::recipe(None)
            .input("Ore", 1.0)
            .output("Plate", 1.0)
            .target(10.0),
    );
    let plate = builder.add(NodeSpec::consumer("Plate"));
    builder.link(&[ore, recipe, plate]);
    let mut data = builder.build();
    solve(&mut data);
    assert_close(10.0, data.supply_rate("Ore").into());
    assert_close(10.0, data.consumed_rate("Plate").into());
}

#[test]
fn partial_graph() {
    let mut builder = GraphBuilder::new();
    builder.add(NodeSpec::recipe(None).input("Ore", 1.0).output("Plate", 1.0));
    let mut data = builder.build();
    solve(&mut data);
    let first = data.graph.nodes().next().expect("one node").id();
    assert_close(0.0, data.graph.actual_rate(first));
}

#[test]
fn single_fixed_recipe() {
    let mut builder = GraphBuilder::new();
    builder.add(
        NodeSpec::recipe(None)
            .input("Ore", 1.0)
            .output("Plate", 1.0)
            .target(10.0),
    );
    let mut data = builder.build();
    solve(&mut data);
    let first = data.graph.nodes().next().expect("one node").id();
    assert_close(10.0, data.graph.actual_rate(first));
}

#[test]
fn disjoint_graph() {
    let mut builder = GraphBuilder::new();
    let plate_supply = builder.add(NodeSpec::supply("Plate"));
    let plate_consumer = builder.add(NodeSpec::consumer("Plate").target(10.0));
    builder.link(&[plate_supply, plate_consumer]);
    let ore_supply = builder.add(NodeSpec::supply("Ore"));
    let ore_consumer = builder.add(NodeSpec::consumer("Ore").target(10.0));
    builder.link(&[ore_supply, ore_consumer]);
    let mut data = builder.build();
    solve(&mut data);
    assert_close(10.0, data.supply_rate("Plate").into());
    assert_close(10.0, data.supply_rate("Ore").into());
}

#[test]
fn recipe_linked_to_self() {
    let mut builder = GraphBuilder::new();
    let ore = builder.add(NodeSpec::supply("Ore"));
    let recipe = builder.add(
        NodeSpec::recipe(None)
            .input("Ore", 1.0)
            .input("Tool", 1.0)
            .output("Plate", 1.0)
            .output("Tool", 1.0),
    );
    let plate = builder.add(NodeSpec::consumer("Plate").target(10.0));
    builder.link(&[ore, recipe, plate]);
    let mut data = builder.build();
    solve(&mut data);
    assert_close(10.0, data.supply_rate("Ore").into());
}

#[test]
fn cycle() {
    let mut builder = GraphBuilder::new();
    let fixer = builder.add(
        NodeSpec::recipe(Some("fixer"))
            .input("Broken", 5.0)
            .output("Fixed", 5.0),
    );
    let breaker = builder.add(
        NodeSpec::recipe(Some("breaker"))
            .input("Fixed", 1.0)
            .output("Broken", 1.0)
            .target(10.0),
    );
    builder.link(&[fixer, breaker]);
    builder.link(&[breaker, fixer]);
    let mut data = builder.build();
    solve(&mut data);
    assert_close(2.0, data.recipe_rate("fixer").into());
}

#[test]
fn no_input_recipe() {
    let mut builder = GraphBuilder::new();
    let water = builder.add(NodeSpec::recipe(None).output("Water", 100.0));
    let ice = builder.add(NodeSpec::recipe(None).input("Water", 1.0).output("Ice", 1.0));
    let consumer = builder.add(NodeSpec::consumer("Ice").target(10.0));
    builder.link(&[water, ice, consumer]);
    let mut data = builder.build();
    solve(&mut data);
    assert_close(10.0, data.consumed_rate("Ice").into());
}

#[test]
fn recipe_with_efficiency_bonus() {
    let mut builder = GraphBuilder::new();
    let ore = builder.add(NodeSpec::supply("Ore"));
    let recipe = builder.add(
        NodeSpec::recipe(None)
            .input("Ore", 1.0)
            .output("Plate", 1.0)
            .efficiency(0.25),
    );
    let plate = builder.add(NodeSpec::consumer("Plate").target(10.0));
    builder.link(&[ore, recipe, plate]);
    let mut data = builder.build();
    solve(&mut data);
    assert_close(8.0, data.supply_rate("Ore").into());
}

#[test]
fn recipe_can_be_over_supplied() {
    let mut builder = GraphBuilder::new();
    let recipe = builder.add(NodeSpec::recipe(Some("furnace")).input("Ore", 1.0).output("Plate", 1.0));
    let primary = builder.add(NodeSpec::supply("Ore").target(20.0));
    let dual = builder.add(NodeSpec::supply("Ore").target(10.0));
    let plate = builder.add(NodeSpec::consumer("Plate").target(10.0));
    let ore = builder.add(NodeSpec::consumer("Ore").target(5.0));
    builder.link(&[primary, recipe, plate]);
    builder.link(&[dual, recipe]);
    builder.link(&[dual, ore]);
    let mut data = builder.build();
    solve(&mut data);
    assert_close(10.0, data.consumed_rate("Plate").into());
    // The manual supplier on the furnace line delivers its full target even though only 10
    // plates are needed.
    let primary = data.node(primary);
    assert_close(20.0, data.recipe_input_rate("furnace", "Ore", Some(primary)));
    // The second supplier also reaches the furnace; the ore coming in exceeds what it uses.
    assert_close(25.0, data.recipe_input_rate("furnace", "Ore", None));
}

#[test]
fn minimize_over_supply() {
    let mut builder = GraphBuilder::new();
    let recipe = builder.add(NodeSpec::recipe(Some("furnace")).input("Ore", 1.0).output("Plate", 1.0));
    let dual = builder.add(NodeSpec::supply("Ore").target(25.0));
    let plate = builder.add(NodeSpec::consumer("Plate").target(10.0));
    let ore = builder.add(NodeSpec::consumer("Ore"));
    builder.link(&[dual, recipe, plate]);
    builder.link(&[dual, ore]);
    let mut data = builder.build();
    solve(&mut data);
    assert_close(15.0, data.consumed_rate("Ore").into());
    assert_close(10.0, data.consumed_rate("Plate").into());
}

#[test]
fn over_production() {
    let mut builder = GraphBuilder::new();
    let ore = builder.add(NodeSpec::supply("Ore"));
    let recipe = builder.add(
        NodeSpec::recipe(None)
            .input("Ore", 1.0)
            .output("Plate", 1.0)
            .target(15.0),
    );
    let plate = builder.add(NodeSpec::consumer("Plate").target(10.0));
    builder.link(&[ore, recipe, plate]);
    let mut data = builder.build();
    solve(&mut data);
    assert_close(15.0, data.supply_rate("Ore").into());
    // Links are allowed to back up, so it is ok to match the target here.
    assert_close(10.0, data.consumed_rate("Plate").into());
}

#[test]
fn under_production() {
    let mut builder = GraphBuilder::new();
    let ore = builder.add(NodeSpec::supply("Ore"));
    let recipe = builder.add(
        NodeSpec::recipe(None)
            .input("Ore", 1.0)
            .output("Plate", 1.0)
            .target(5.0),
    );
    let plate = builder.add(NodeSpec::consumer("Plate").target(10.0));
    builder.link(&[ore, recipe, plate]);
    let mut data = builder.build();
    solve(&mut data);
    assert_close(data.supply_rate("Ore").into(), data.consumed_rate("Plate").into());
}

#[test]
fn prefer_use_of_over_supply_than_from_suppliers() {
    let mut builder = GraphBuilder::new();
    let recipe = builder.add(NodeSpec::recipe(None).output("Plate", 1.0).output("Waste", 1.0));
    let acid = builder.add(NodeSpec::recipe(None).output("Acid", 1.0).input("Waste", 5.0));
    let target = builder.add(
        NodeSpec::recipe(None)
            .output("Battery", 1.0)
            .input("Plate", 1.0)
            .input("Acid", 1.0),
    );
    let battery = builder.add(NodeSpec::consumer("Battery").target(10.0));
    let acid_supply = builder.add(NodeSpec::supply("Acid"));
    builder.link(&[recipe, target, battery]);
    builder.link(&[acid_supply, target]);
    builder.link(&[recipe, acid, target]);
    let mut data = builder.build();
    solve(&mut data);
    assert_close(10.0, data.consumed_rate("Battery").into());
    // 10 plate makes 2 acid, so 8 must come from the supply.
    assert_close(8.0, data.supply_rate("Acid").into());
}

/// Resources "pooled" in the passthrough node and extra refinery cycles were used instead of
/// cracking, which is what happens without the passthrough node. The two must be equivalent.
#[test]
fn passthrough_does_not_alter_solve() {
    let build = |use_passthrough: bool| {
        let mut builder = GraphBuilder::new();
        let water = builder.add(NodeSpec::supply("Water"));
        let oil = builder.add(NodeSpec::supply("Oil"));
        let refining = builder.add(
            NodeSpec::recipe(None)
                .input("Water", 5.0)
                .input("Oil", 10.0)
                .output("Heavy", 1.0)
                .output("Light", 4.5)
                .output("Gas", 5.5),
        );
        let heavy_cracking = builder.add(
            NodeSpec::recipe(Some("Cracking"))
                .input("Heavy", 4.0)
                .input("Water", 3.0)
                .output("Light", 3.0),
        );
        let light_cracking = builder.add(
            NodeSpec::recipe(None)
                .input("Light", 3.0)
                .input("Water", 3.0)
                .output("Gas", 2.0),
        );
        let target = builder.add(NodeSpec::consumer("Gas").target(12.0));

        if use_passthrough {
            let heavy = builder.add(NodeSpec::passthrough("Heavy"));
            builder.link(&[oil, refining, heavy, heavy_cracking, light_cracking, target]);
        } else {
            builder.link(&[oil, refining, heavy_cracking, light_cracking, target]);
        }
        for recipe in [refining, heavy_cracking, light_cracking] {
            builder.link(&[water, recipe]);
        }
        builder.link(&[refining, light_cracking]);
        builder.link(&[refining, target]);
        builder.build()
    };
    let (mut data_a, mut data_b) = (build(false), build(true));
    solve(&mut data_a);
    solve(&mut data_b);

    assert_close(12.0, data_a.consumed_rate("Gas").into());
    assert_close(12.0, data_b.consumed_rate("Gas").into());
    assert_close(
        data_a.recipe_input_rate("Cracking", "Heavy", None),
        data_b.recipe_input_rate("Cracking", "Heavy", None),
    );
    assert_close(data_a.supply_rate("Oil").into(), data_b.supply_rate("Oil").into());
}

/// Kovarex enrichment makes less uranium 238 than it takes (5 for 2): looped back to itself
/// there is no way to satisfy the input, so the solution is 0, not an error.
#[test]
fn kovarex_loop_solves_to_zero() {
    for target in [0.0, 1.0] {
        let mut builder = GraphBuilder::new();
        let kovarex = builder.add(
            NodeSpec::recipe(None)
                .input("U238", 5.0)
                .output("U238", 2.0)
                .target(target),
        );
        builder.link(&[kovarex, kovarex]);
        let mut data = builder.build();
        solve(&mut data);
        let id = data.node(kovarex);
        assert_close(0.0, data.graph.actual_rate(id));
        for link in data.graph[id].output_links() {
            assert_close(0.0, data.graph.link_throughput(*link));
        }
    }
}

/// Coal liquefaction makes more heavy oil than it takes (25 for 90): there is a solution, with
/// oversupply.
#[test]
fn looped_recipe_with_extra_output_solves() {
    let mut builder = GraphBuilder::new();
    let liquefaction = builder.add(
        NodeSpec::recipe(None)
            .input("Heavy", 25.0)
            .output("Heavy", 90.0)
            .target(1.0),
    );
    builder.link(&[liquefaction, liquefaction]);
    let mut data = builder.build();
    solve(&mut data);
    assert_close(1.0, data.graph.actual_rate(data.node(liquefaction)));
}

/// Pulling output nodes without anything that limits a path makes the model unbounded, which
/// has no solution: every rate is 0, the error is returned.
#[test]
fn unbounded_pull_has_no_solution() {
    let mut builder = GraphBuilder::new();
    let ore = builder.add(NodeSpec::supply("Ore"));
    let recipe = builder.add(NodeSpec::recipe(None).input("Ore", 1.0).output("Plate", 1.0));
    let plate = builder.add(NodeSpec::consumer("Plate"));
    builder.link(&[ore, recipe, plate]);
    let mut data = builder.build();
    data.graph.pull_output_nodes = true;

    let errors = data.graph.optimize(&data.ctx.data);
    let error = only_error(&errors);
    assert_eq!(
        error.to_string(),
        "Solver failed to find a solution for a connected node group"
    );
    assert_eq!(error.nodes.len(), 3);
    for node in data.graph.nodes() {
        assert_eq!(node.actual_rate_per_sec(), 0.0);
        assert!(node.is_clean());
    }
    assert!(data.graph.links().all(|l| l.throughput_per_sec() == 0.0));
}

/// Pulling output nodes in a graph where everything is limited has a solution.
#[test]
fn pull_with_limits_solves() {
    let mut builder = GraphBuilder::new();
    let ore = builder.add(NodeSpec::supply("Ore").target(10.0));
    let recipe = builder.add(NodeSpec::recipe(None).input("Ore", 1.0).output("Plate", 1.0));
    let plate = builder.add(NodeSpec::consumer("Plate"));
    builder.link(&[ore, recipe, plate]);
    let mut data = builder.build();
    data.graph.pull_output_nodes = true;
    solve(&mut data);
    assert_close(10.0, data.consumed_rate("Plate").into());
}

/// Components are solved on their own: one without solution does not take the others with it.
#[test]
fn components_are_solved_separately() {
    let mut builder = GraphBuilder::new();
    let ore = builder.add(NodeSpec::supply("Ore"));
    let recipe = builder.add(NodeSpec::recipe(None).input("Ore", 1.0).output("Plate", 1.0));
    let plate = builder.add(NodeSpec::consumer("Plate"));
    builder.link(&[ore, recipe, plate]);
    let supply = builder.add(NodeSpec::supply("Gear").target(10.0));
    let consumer = builder.add(NodeSpec::consumer("Gear").target(10.0));
    builder.link(&[supply, consumer]);
    let mut data = builder.build();
    data.graph.pull_output_nodes = true;

    let errors = data.graph.optimize(&data.ctx.data);
    let error = only_error(&errors);
    assert!(error.nodes.contains(&data.node(ore)));
    assert!(!error.nodes.contains(&data.node(supply)));
    assert_close(0.0, data.supply_rate("Ore").into());
    assert_close(10.0, data.supply_rate("Gear").into());
}

/// Each component without solution is logged once, with the C# line; solved ones are not.
#[test]
fn failure_is_logged() {
    let mut builder = GraphBuilder::new();
    let ore = builder.add(NodeSpec::supply("Ore"));
    let sink = builder.add(NodeSpec::consumer("Ore"));
    builder.link(&[ore, sink]);
    let supply = builder.add(NodeSpec::supply("Gear"));
    let consumer = builder.add(NodeSpec::consumer("Gear").target(10.0));
    builder.link(&[supply, consumer]);
    let mut data = builder.build();
    data.graph.pull_output_nodes = true;

    let lines = logged_errors(|| {
        assert_eq!(data.graph.optimize(&data.ctx.data).len(), 1);
    });
    assert_eq!(lines, ["Solver failed to find a solution for a connected node group"]);
}

/// The failure carries the model, like `GoogleSolver.ToString`, for test failure messages.
#[test]
fn failure_dumps_the_model() {
    let mut builder = GraphBuilder::new();
    let ore = builder.add(NodeSpec::supply("Ore"));
    let plate = builder.add(NodeSpec::consumer("Ore"));
    builder.link(&[ore, plate]);
    let mut data = builder.build();
    data.graph.pull_output_nodes = true;
    let errors = data.graph.optimize(&data.ctx.data);
    let dump = &only_error(&errors).model;
    assert!(dump.starts_with("== Constraints\n"), "{dump}");
    assert!(dump.contains("\n\n\n== Variables\n"), "{dump}");
    // Names are lowercase without spaces.
    assert!(dump.contains("supply-node-for:-ore"), "{dump}");
}

#[test]
fn model_dump_lists_constraints_and_solution() {
    let mut solver = ProductionSolver::new(false, 10.0, 1.0, 100.0);
    let node = crate::nodes::NodeId(1);
    solver.add_node(node, "Test Node");
    solver.add_target(node, 10.0);
    let solution = solver.solve().expect("solution");
    assert_close(10.0, solution.actual_rate(node));

    let dump = solver.to_string();
    assert!(dump.contains("1 * node:actual:1:test-node:1 + 1 * node:error:1:test-node:2 → (10, 10)\n"));
    assert!(dump.contains("\nnode:actual:1:test-node:1 = "), "{dump}");
}

#[test]
fn empty_graph_has_an_empty_solution() {
    let mut solver = ProductionSolver::new(false, 10.0, 1.0, 100.0);
    let solution = solver.solve().expect("solution");
    assert_eq!(solution.actual_rate(crate::nodes::NodeId(0)), 0.0);
}

/// Calculations are skipped while paused and run once unpaused.
#[test]
fn update_node_values_respects_pause() {
    let mut builder = GraphBuilder::new();
    let supply = builder.add(NodeSpec::supply("Plate"));
    let consumer = builder.add(NodeSpec::consumer("Plate").target(10.0));
    builder.link(&[supply, consumer]);
    let mut data = builder.build();

    data.graph.pause_updates = true;
    assert!(data.graph.update_node_values(&data.ctx.data).is_empty());
    assert_close(0.0, data.supply_rate("Plate").into());

    data.graph.pause_updates = false;
    assert!(data.graph.update_node_values(&data.ctx.data).is_empty());
    assert_close(10.0, data.supply_rate("Plate").into());
}

/// Solved components are clean and left alone until something in them changes.
#[test]
fn clean_components_are_not_solved_again() {
    let mut builder = GraphBuilder::new();
    let supply = builder.add(NodeSpec::supply("Plate"));
    let consumer = builder.add(NodeSpec::consumer("Plate").target(10.0));
    builder.link(&[supply, consumer]);
    let mut data = builder.build();
    solve(&mut data);

    let id = data.node(supply);
    data.graph.set_solved_rate(id, 3.0);
    solve(&mut data);
    assert_close(3.0, data.graph.actual_rate(id));
}
