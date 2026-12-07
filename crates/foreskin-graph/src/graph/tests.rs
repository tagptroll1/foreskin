use super::*;
use crate::nodes::{NodeState, RateType, Resolution};
use crate::test_util::{GraphBuilder, NodeSpec, TestContext, simple_chain};

fn at(x: i32, y: i32) -> Point {
    Point::new(x, y)
}

/// supplier -> passthrough -> consumer, all of one item.
fn line() -> (TestContext, Graph, [NodeId; 3], ItemQualityPair) {
    let mut ctx = TestContext::new();
    let iron = ctx.item("iron");
    let mut graph = ctx.graph();
    let supplier = graph.create_supplier_node(&ctx.data, iron, at(0, 0));
    let pass = graph.create_passthrough_node(&ctx.data, iron, at(0, -100));
    let consumer = graph.create_consumer_node(&ctx.data, iron, at(0, -200));
    (ctx, graph, [supplier, pass, consumer], iron)
}

#[test]
fn new_graph_has_csharp_defaults() {
    let graph = Graph::new();
    assert_eq!(graph.rate_unit, RateUnit::Per1Sec);
    assert_eq!(graph.default_node_direction, NodeDirection::Up);
    assert!(!graph.pull_output_nodes && !graph.pause_updates);
    // MainForm.NewGraph's values, not the C# constructor's (docs/porting.md, deviations).
    assert_eq!(graph.pull_output_nodes_power, 1.0);
    assert_eq!(graph.low_priority_power, 2.0);
    assert_eq!(graph.max_quality_steps, 0);
    assert_eq!(graph.bounds(), Bounds::default());
}

#[test]
fn node_ids_count_up_and_restart_after_clear() {
    let (ctx, mut graph, [supplier, pass, consumer], iron) = line();
    assert_eq!([supplier, pass, consumer], [NodeId(0), NodeId(1), NodeId(2)]);
    graph.delete_node(&ctx.data, consumer).unwrap();
    assert_eq!(graph.create_consumer_node(&ctx.data, iron, at(0, 0)), NodeId(3));

    graph.serialize_node_ids = Some(BTreeSet::new());
    graph.clear();
    assert_eq!(graph.nodes().count() + graph.links().count(), 0);
    assert!(graph.serialize_node_ids.is_none());
    assert_eq!(graph.create_consumer_node(&ctx.data, iron, at(0, 0)), NodeId(0));
}

#[test]
fn new_nodes_take_the_default_direction_and_are_dirty() {
    let mut ctx = TestContext::new();
    let iron = ctx.item("iron");
    let mut graph = ctx.graph();
    graph.default_node_direction = NodeDirection::Down;
    let id = graph.create_supplier_node(&ctx.data, iron, at(5, 6));

    let node = &graph[id];
    assert_eq!(node.direction, NodeDirection::Down);
    assert_eq!(node.location, at(5, 6));
    assert_eq!(node.rate_type(), RateType::Auto);
    assert_eq!(node.state(), NodeState::MissingLink);
    assert!(!node.is_clean());
}

#[test]
fn node_inputs_outputs_and_ratios() {
    let (_ctx, graph, [supplier, pass, consumer], iron) = line();

    assert_eq!(graph[supplier].inputs(), []);
    assert_eq!(graph[supplier].outputs(), [iron]);
    assert_eq!(graph[supplier].input_rate_for(iron), None);
    assert_eq!(graph[supplier].output_rate_for(iron), Some(1.0));

    assert_eq!(graph[pass].inputs(), [iron]);
    assert_eq!(graph[pass].outputs(), [iron]);
    assert_eq!(graph[pass].input_rate_for(iron), Some(1.0));
    assert_eq!(graph[pass].output_rate_for(iron), Some(1.0));

    assert_eq!(graph[consumer].inputs(), [iron]);
    assert_eq!(graph[consumer].outputs(), []);
    assert_eq!(graph[consumer].input_rate_for(iron), Some(1.0));
    assert_eq!(graph[consumer].output_rate_for(iron), None);

    let suppliers: Vec<_> = graph.suppliers(iron).map(Node::id).collect();
    assert_eq!(suppliers, [supplier, pass]);
    let consumers: Vec<_> = graph.consumers(iron).map(Node::id).collect();
    assert_eq!(consumers, [pass, consumer]);
}

#[test]
fn links_connect_once_and_update_states() {
    let (ctx, mut graph, [supplier, pass, consumer], iron) = line();
    let upper = graph.create_link(&ctx.data, pass, consumer, iron).unwrap();
    assert_eq!(graph[consumer].state(), NodeState::Clean);
    assert_eq!(graph[pass].state(), NodeState::MissingLink);

    graph.set_solved_rate(consumer, 0.0);
    let lower = graph.create_link(&ctx.data, supplier, pass, iron).unwrap();
    assert_eq!(graph[supplier].state(), NodeState::Clean);
    assert_eq!(graph[pass].state(), NodeState::Clean);
    // The change reaches through the passthrough.
    assert!(!graph[consumer].is_clean());
    assert!(graph[lower].is_valid());

    assert_eq!(graph.create_link(&ctx.data, supplier, pass, iron), Ok(lower));
    assert_eq!(graph.links().count(), 2);
    assert_eq!(graph[pass].input_links(), [lower]);
    assert_eq!(graph[pass].output_links(), [upper]);

    graph.set_solved_rate(supplier, 0.0);
    graph.delete_link(&ctx.data, upper).unwrap();
    assert!(!graph[supplier].is_clean());
    assert_eq!(graph[consumer].state(), NodeState::MissingLink);
    assert_eq!(graph[pass].state(), NodeState::MissingLink);
    let again = graph.delete_link(&ctx.data, upper);
    assert_eq!(again, Err(GraphError::UnknownLink(upper)));
}

#[test]
fn bad_links_are_refused() {
    let (mut ctx, mut graph, [supplier, _, consumer], iron) = line();
    let copper = ctx.item("copper");
    let gone = NodeId(50);

    assert_eq!(
        graph.create_link(&ctx.data, consumer, supplier, iron),
        Err(GraphError::NotAnOutput(consumer))
    );
    assert_eq!(
        graph.create_link(&ctx.data, supplier, supplier, iron),
        Err(GraphError::NotAnInput(supplier))
    );
    assert_eq!(
        graph.create_link(&ctx.data, supplier, consumer, copper),
        Err(GraphError::NotAnOutput(supplier))
    );
    assert_eq!(
        graph.create_link(&ctx.data, supplier, gone, iron),
        Err(GraphError::UnknownNode(gone))
    );
    assert_eq!(graph.delete_node(&ctx.data, gone), Err(GraphError::UnknownNode(gone)));
    assert_eq!(graph.links().count(), 0);
}

#[test]
fn deleting_a_node_deletes_its_links() {
    let (ctx, mut graph, [supplier, pass, consumer], iron) = line();
    graph.create_link(&ctx.data, supplier, pass, iron).unwrap();
    graph.create_link(&ctx.data, pass, consumer, iron).unwrap();
    graph.create_link(&ctx.data, pass, pass, iron).unwrap();

    graph.delete_node(&ctx.data, pass).unwrap();

    assert_eq!(graph.links().count(), 0);
    assert!(graph.node(pass).is_none());
    assert_eq!(graph[supplier].state(), NodeState::MissingLink);
    assert_eq!(graph[consumer].input_links(), []);
}

#[test]
fn connected_components_skip_clean_groups_on_request() {
    let (mut ctx, mut graph, [supplier, pass, consumer], iron) = line();
    let copper = ctx.item("copper");
    let lone = graph.create_supplier_node(&ctx.data, copper, at(0, 0));
    graph.create_link(&ctx.data, pass, consumer, iron).unwrap();
    graph.create_link(&ctx.data, supplier, pass, iron).unwrap();

    let all = vec![vec![supplier, pass, consumer], vec![lone]];
    assert_eq!(graph.connected_components(true), all);
    assert_eq!(graph.connected_components(false), all);

    for id in [supplier, pass, consumer] {
        graph.set_solved_rate(id, 1.0);
    }
    assert_eq!(graph.connected_components(false), [vec![lone]]);
    assert_eq!(graph.connected_components(true), all);

    // One dirty node brings its whole group back.
    graph.set_rate_type(&ctx.data, consumer, RateType::Manual);
    assert_eq!(graph.connected_components(false), all);

    graph.update_node_states(&ctx.data, false);
    graph.set_solved_rate(consumer, 1.0);
    graph.set_solved_rate(lone, 1.0);
    graph.update_node_states(&ctx.data, false);
    assert!(graph.connected_components(false).is_empty());
    graph.update_node_states(&ctx.data, true);
    assert_eq!(graph.connected_components(false), all);
}

#[test]
fn rates_use_the_rate_unit() {
    let (ctx, mut graph, [supplier, pass, consumer], iron) = line();
    graph.rate_unit = RateUnit::Per1Min;
    assert_eq!(graph.set_value_description(consumer), "Item Flowrate (per 1 min)");
    assert_eq!(graph.max_desired_set_value(consumer), 1e7);

    graph.set_rate_type(&ctx.data, consumer, RateType::Manual);
    graph.set_desired_set_value(&ctx.data, consumer, 120.0);
    assert_eq!(graph[consumer].desired_rate_per_sec(), 2.0);
    assert_eq!(graph.desired_set_value(&ctx.data, consumer), 120.0);
    assert!(graph.manual_rate_not_met(&ctx.data, consumer));

    graph.set_solved_rate(consumer, 2.0);
    assert!(!graph.manual_rate_not_met(&ctx.data, consumer));
    assert_eq!(graph.actual_set_value(&ctx.data, consumer), 120.0);
    assert_eq!(graph.consume_rate(consumer, iron), Some(120.0));
    assert_eq!(graph.supply_rate(consumer, iron), None);
    // Setting the same value again still asks for a new solve.
    graph.set_desired_set_value(&ctx.data, consumer, 120.0);
    assert!(!graph[consumer].is_clean());

    graph.set_solved_rate(pass, 0.5);
    assert_eq!(graph.consume_rate(pass, iron), Some(30.0));
    assert_eq!(graph.supply_rate(pass, iron), Some(30.0));

    graph.set_solved_rate(supplier, 1.0);
    assert_eq!(graph.consume_rate(supplier, iron), None);
    assert_eq!(graph.supply_rate(supplier, iron), Some(60.0));
    graph.set_rate_type(&ctx.data, supplier, RateType::Manual);
    graph.set_desired_rate_per_sec(&ctx.data, supplier, 3.0);
    assert_eq!(graph.supply_rate(supplier, iron), Some(180.0));
}

#[test]
fn overproduction_tolerances() {
    let (ctx, mut graph, [supplier, _, consumer], iron) = line();
    let link = graph.create_link(&ctx.data, supplier, consumer, iron).unwrap();
    let mut over = |produced: f64, used: f64| {
        graph.set_solved_rate(supplier, produced);
        graph.set_link_throughput_per_sec(link, used);
        assert_eq!(graph.supply_used_rate(supplier, iron), used);
        graph.is_overproducing(supplier)
    };

    assert!(!over(0.0, 0.0));
    assert!(!over(0.00009, 0.0));
    assert!(over(0.0001, 0.0));
    assert!(!over(1000.9, 1000.0));
    assert!(over(1001.1, 1000.0));
    assert!(!over(0.5045, 0.5));
    assert!(over(0.506, 0.5));
    assert!(!over(1.0, 2.0));
    assert!(!graph.is_overproducing(consumer));
}

#[test]
fn error_resolutions() {
    let mut ctx = TestContext::new();
    let steam = ctx.fluid("steam");
    let hot = ctx.recipe("hot");
    ctx.data.recipe_add_product(hot, steam.item, 1.0, 0.0, 500.0);
    let cold = ctx.recipe("cold");
    ctx.data.recipe_add_ingredient(cold, steam.item, 1.0, 0.0, 100.0);
    let mut graph = ctx.graph();
    let hot = ctx.recipe_node(&mut graph, hot, at(0, 0));
    let cold = ctx.recipe_node(&mut graph, cold, at(0, 0));
    let pass = graph.create_passthrough_node(&ctx.data, steam, at(0, 0));
    assert!(graph.error_resolutions(pass).is_empty());
    graph.create_link(&ctx.data, hot, pass, steam).unwrap();
    let bad = graph.create_link(&ctx.data, pass, cold, steam).unwrap();

    assert!(!graph[bad].is_valid());
    assert_eq!(graph[pass].state(), NodeState::Error);
    assert_eq!(graph[pass].errors(&ctx.data), ["> Some links are invalid!"]);
    assert!(graph[pass].warnings(&ctx.data).is_empty());
    assert_eq!(graph.error_resolutions(pass), [Resolution::DeleteNode]);
    assert_eq!(graph.error_resolutions(cold), [Resolution::DeleteInvalidLinks]);
    assert_eq!(Resolution::DeleteInvalidLinks.label(), "Delete invalid links");

    graph
        .apply_resolution(&ctx.data, cold, Resolution::DeleteInvalidLinks)
        .unwrap();
    assert!(graph.link(bad).is_none());
    assert_eq!(graph[pass].state(), NodeState::MissingLink);
    graph.apply_resolution(&ctx.data, pass, Resolution::DeleteNode).unwrap();
    assert!(graph.node(pass).is_none());
}

#[test]
fn bounds_and_fragment() {
    let (ctx, mut graph, [supplier, pass, consumer], iron) = line();
    graph.create_link(&ctx.data, supplier, pass, iron).unwrap();
    let upper = graph.create_link(&ctx.data, pass, consumer, iron).unwrap();
    graph.node_mut(consumer).unwrap().location = at(300, -200);
    assert_eq!(
        graph.bounds(),
        Bounds {
            x: -200,
            y: -400,
            width: 700,
            height: 600
        }
    );

    assert_eq!(graph.fragment().0.len(), 3);
    graph.serialize_node_ids = Some(BTreeSet::from([pass, consumer]));
    let (nodes, links) = graph.fragment();
    assert_eq!(nodes.iter().map(|n| n.id()).collect::<Vec<_>>(), [pass, consumer]);
    assert_eq!(links.iter().map(|l| l.id()).collect::<Vec<_>>(), [upper]);
}

#[test]
fn builder_builds_the_simple_chain() {
    let (builder, handles) = simple_chain();
    let mut built = builder.build();
    let [ore, recipe, plate] = handles.map(|h| built.node(h));

    assert_eq!(built.graph.links().count(), 2);
    assert_eq!(built.graph[plate].rate_type(), RateType::Manual);
    assert_eq!(built.graph[plate].desired_rate_per_sec(), 10.0);
    assert_eq!(built.graph[ore].rate_type(), RateType::Auto);
    for id in [ore, recipe, plate] {
        assert_eq!(built.graph[id].state(), NodeState::Clean);
    }

    built.graph.set_solved_rate(ore, 10.0);
    built.graph.set_solved_rate(plate, 10.0);
    let into_recipe = built.graph[recipe].input_links()[0];
    built.graph.set_link_throughput_per_sec(into_recipe, 10.0);
    assert_eq!(built.supply_rate("Ore"), 10.0);
    assert_eq!(built.consumed_rate("Plate"), 10.0);
    assert_eq!(built.recipe_rate("chain"), 0.0);
    assert_eq!(built.recipe_input_rate("chain", "Ore", None), 10.0);
    assert_eq!(built.recipe_input_rate("chain", "Ore", Some(ore)), 10.0);
    assert_eq!(built.recipe_input_rate("chain", "Ore", Some(plate)), 0.0);
}

#[test]
fn builder_names_anonymous_recipes() {
    let mut builder = GraphBuilder::new();
    let first = builder.add(NodeSpec::recipe(None).output("a", 2.0));
    let second = builder.add(NodeSpec::recipe(None).input("a", 1.0));
    builder.link(&[first, second]);
    let built = builder.build();
    assert_eq!(built.graph.links().count(), 1);
}
