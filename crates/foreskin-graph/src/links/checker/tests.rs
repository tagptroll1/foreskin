//! Port of `Graph/LinkCheckerTests.cs`. The C# tests go through the editing session; its view
//! model overloads only resolve ids to nodes, which is what the id based functions here do.
//! The `PropertyChanged` events of its `KeyNode` tests belong to the session.

use super::*;
use crate::nodes::Point;
use crate::test_util::{BuiltData, GraphBuilder, NodeSpec, TestContext, simple_chain};

fn chain() -> (BuiltData, NodeId, NodeId, ItemQualityPair) {
    let (builder, [supplier, recipe, _]) = simple_chain();
    let mut built = builder.build();
    let ore = built.ctx.item("Ore");
    let (supplier, recipe) = (built.node(supplier), built.node(recipe));
    (built, supplier, recipe, ore)
}

/// A recipe producing steam at `produced` degrees and one accepting up to `accepted`.
fn steam_pair(produced: f64, accepted: f64) -> (TestContext, Graph, NodeId, NodeId, ItemQualityPair) {
    let mut ctx = TestContext::new();
    let steam = ctx.fluid("steam");
    let producer = ctx.recipe("produce-steam");
    ctx.data.recipe_add_product(producer, steam.item, 1.0, 0.0, produced);
    let consumer = ctx.recipe("consume-steam");
    let max = accepted;
    ctx.data.recipe_add_ingredient(consumer, steam.item, 1.0, 0.0, max);

    let mut graph = ctx.graph();
    let producer = ctx.recipe_node(&mut graph, producer, Point::default());
    let consumer = ctx.recipe_node(&mut graph, consumer, Point::new(120, 0));
    (ctx, graph, producer, consumer, steam)
}

#[test]
fn valid_item_flow_is_possible() {
    let (built, supplier, recipe, ore) = chain();
    let (data, graph) = (&built.ctx.data, &built.graph);
    assert!(is_possible_connection(data, graph, ore, supplier, recipe));
    // The other way around neither end has the item on that side.
    assert!(!is_possible_connection(data, graph, ore, recipe, supplier));
}

#[test]
fn wrong_item_is_not_possible() {
    let mut ctx = TestContext::new();
    let (iron, copper) = (ctx.item("iron"), ctx.item("copper"));
    let mut graph = ctx.graph();
    let supplier = graph.create_supplier_node(&ctx.data, iron, Point::default());
    let consumer = graph.create_consumer_node(&ctx.data, copper, Point::new(40, 0));

    assert!(!is_possible_connection(&ctx.data, &graph, iron, supplier, consumer));
}

#[test]
fn unknown_node_is_not_possible() {
    let (built, supplier, _, ore) = chain();
    let (data, graph) = (&built.ctx.data, &built.graph);
    assert!(!is_possible_connection(data, graph, ore, supplier, NodeId(99)));
}

#[test]
fn incompatible_fluid_temperatures_are_not_possible() {
    let (ctx, graph, producer, consumer, steam) = steam_pair(500.0, 100.0);
    assert!(!is_possible_connection(&ctx.data, &graph, steam, producer, consumer));
}

#[test]
fn compatible_fluid_temperatures_are_possible() {
    let (ctx, graph, producer, consumer, steam) = steam_pair(100.0, 500.0);
    assert!(is_possible_connection(&ctx.data, &graph, steam, producer, consumer));
}

#[test]
fn temperature_range_without_fluid_is_ignored() {
    let (built, _, recipe, _) = chain();
    let (data, graph) = (&built.ctx.data, &built.graph);
    let range = temperature_range(data, graph, None, Some(recipe), LinkType::Output, true);
    assert_eq!(range, FRange::ignored());
    let none = temperature_range(data, graph, None, None, LinkType::Input, true);
    assert_eq!(none, FRange::ignored());
}

#[test]
fn creating_a_link_with_wrong_temperature_marks_it_invalid() {
    let (ctx, mut graph, producer, consumer, steam) = steam_pair(500.0, 100.0);

    let link = graph.create_link(&ctx.data, producer, consumer, steam).unwrap();

    assert!(!graph[link].is_valid());
    assert!(!graph.all_links_valid(producer));
    assert_eq!(graph[consumer].state(), crate::nodes::NodeState::Error);
}

#[test]
fn temperatures_are_followed_through_passthroughs() {
    let (mut ctx, mut graph, producer, consumer, steam) = steam_pair(500.0, 100.0);
    let hot = ctx.recipe("produce-hot-steam");
    ctx.data.recipe_add_product(hot, steam.item, 1.0, 0.0, 800.0);
    let hot = ctx.recipe_node(&mut graph, hot, Point::default());
    let first = graph.create_passthrough_node(&ctx.data, steam, Point::default());
    let second = graph.create_passthrough_node(&ctx.data, steam, Point::default());
    for supplier in [producer, hot] {
        graph.create_link(&ctx.data, supplier, first, steam).unwrap();
    }
    graph.create_link(&ctx.data, first, second, steam).unwrap();
    // A loop between the passthroughs ends the search instead of repeating it.
    graph.create_link(&ctx.data, second, first, steam).unwrap();

    let fluid = Some(steam.item);
    let supplied = temperature_range(&ctx.data, &graph, fluid, Some(second), LinkType::Output, true);
    assert_eq!(supplied, FRange::new(500.0, 800.0));
    assert!(!is_possible_connection(&ctx.data, &graph, steam, second, consumer));

    // Without itself, the consumer only sees what is below it; with itself, its own limits.
    let own = temperature_range(&ctx.data, &graph, fluid, Some(consumer), LinkType::Input, true);
    assert_eq!(own, FRange::new(0.0, 100.0));
    let below = temperature_range(&ctx.data, &graph, fluid, Some(consumer), LinkType::Input, false);
    assert_eq!(below, FRange::ignored());
}

#[test]
fn consumers_limits_intersect_and_fluid_burners_count() {
    let (mut ctx, mut graph, _, consumer, steam) = steam_pair(500.0, 100.0);
    let burner = ctx.assembler("burner");
    ctx.data[burner].is_temperature_fluid_burner = true;
    ctx.data[burner].fluid_fuel_temperature_range = FRange::new(200.0, 900.0);
    let burning = ctx.recipe("burning");
    let burning = graph.create_recipe_node_with(
        &ctx.data,
        crate::quality::RecipeQualityPair::new(burning, ctx.quality),
        crate::quality::AssemblerQualityPair::new(burner, ctx.quality),
        Point::default(),
    );
    let pass = graph.create_passthrough_node(&ctx.data, steam, Point::default());
    graph.create_link(&ctx.data, pass, consumer, steam).unwrap();

    let fluid = Some(steam.item);
    let burns = temperature_range(&ctx.data, &graph, fluid, Some(burning), LinkType::Input, true);
    assert_eq!(burns, FRange::new(200.0, 900.0));

    // The burner recipe has no steam input of its own, so link it by hand below the pass.
    graph.force_link(pass, burning, steam);
    let both = temperature_range(&ctx.data, &graph, fluid, Some(pass), LinkType::Input, true);
    assert_eq!(both, FRange::new(200.0, 100.0));
}

#[test]
fn key_node_title_follows_the_key_flag() {
    let (mut built, _, recipe, _) = chain();
    let node = built.graph.node_mut(recipe).unwrap();

    node.set_key_node_title("ignored");
    assert_eq!(node.key_node_title(), "");
    node.set_key_node(true);
    assert!(node.is_key_node());
    assert_eq!(node.key_node_title(), recipe.0.to_string());
    node.set_key_node_title("Main bus");
    assert_eq!(node.key_node_title(), "Main bus");
    node.set_key_node(false);
    assert_eq!(node.key_node_title(), "");
}

#[test]
fn builder_links_only_shared_items() {
    let mut builder = GraphBuilder::new();
    let ore = builder.add(NodeSpec::supply("Ore"));
    let pass = builder.add(NodeSpec::passthrough("Ore"));
    let plate = builder.add(NodeSpec::consumer("Plate"));
    builder.link(&[ore, pass, plate]);
    let built = builder.build();

    assert_eq!(built.graph.links().count(), 1);
    assert_eq!(built.graph[built.node(plate)].input_links(), []);
}
