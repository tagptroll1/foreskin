//! `ProductionGraphSessionTests`, `ProductionGraphSessionBridgeTests`,
//! `ProductionGraphSessionCoverageTests`, `NodeViewModelDiagnosticsTests`.

use std::sync::Arc;

use foreskin_data::model::{EntityKind, PlantProcess};

use super::super::{NodeViewKind, Session, SessionEvent};
use super::{ORIGIN, chain, session, view};
use crate::nodes::{NodeDirection, NodeId, NodeKind, NodeState, Point};
use crate::quality::RecipeQualityPair;
use crate::save::{build_graph, load_graph};
use crate::test_util::{TestContext, simple_chain};

fn recipe_id(session: &Session) -> NodeId {
    session
        .graph()
        .nodes()
        .find(|n| matches!(n.kind(), NodeKind::Recipe(_)))
        .map(|n| n.id())
        .expect("recipe node")
}

#[test]
fn create_supplier_node_has_a_view_model() {
    let mut ctx = TestContext::new();
    let iron = ctx.item("iron");
    let mut session = session(ctx);

    let id = session.create_supplier_node(iron, Point::new(10, 20));

    let node = view(&session, id);
    assert_eq!(node.kind, NodeViewKind::Supplier(iron));
    assert_eq!(node.location, Point::new(10, 20));
    assert_eq!(node.title, Some("Infinite Source:"));
    assert_eq!(node.text, "iron");
}

#[test]
fn create_link_has_a_view_model_between_the_nodes() {
    let mut ctx = TestContext::new();
    let iron = ctx.item("iron");
    let mut session = session(ctx);
    let supplier = session.create_supplier_node(iron, ORIGIN);
    let consumer = session.create_consumer_node(iron, Point::new(100, 0));

    let link = session.create_link(supplier, consumer, iron).expect("link");

    let link_view = session.link_view(link).expect("link view");
    assert_eq!((link_view.supplier, link_view.consumer), (supplier, consumer));
    assert_eq!(link_view.item, session.graph()[link].item());
}

#[test]
fn delete_node_removes_its_view_model_and_links() {
    let mut ctx = TestContext::new();
    let iron = ctx.item("iron");
    let mut session = session(ctx);
    let supplier = session.create_supplier_node(iron, ORIGIN);
    let consumer = session.create_consumer_node(iron, Point::new(40, 0));
    let link = session.create_link(supplier, consumer, iron).expect("link");

    session.delete_node(supplier);

    assert!(session.node_view(supplier, false).is_none());
    assert!(session.link_view(link).is_none());
}

#[test]
fn delete_link_empties_the_tabs_of_both_ends() {
    let mut ctx = TestContext::new();
    let iron = ctx.item("iron");
    let mut session = session(ctx);
    let supplier = session.create_supplier_node(iron, ORIGIN);
    let consumer = session.create_consumer_node(iron, Point::new(80, 0));
    let link = session.create_link(supplier, consumer, iron).expect("link");
    assert_eq!(view(&session, consumer).inputs[0].links, [link]);

    session.delete_link(link);

    assert!(session.link_view(link).is_none());
    assert!(view(&session, consumer).inputs[0].links.is_empty());
    assert!(view(&session, supplier).outputs[0].links.is_empty());
}

#[test]
fn clear_resets_views_and_starts_a_new_epoch() {
    let mut ctx = TestContext::new();
    let iron = ctx.item("iron");
    let mut session = session(ctx);
    let first = session.create_supplier_node(iron, ORIGIN);
    let epoch = session.epoch();

    session.clear();

    assert!(session.node_views(false).is_empty());
    assert!(session.link_views().is_empty());
    assert!(session.node_view(first, false).is_none());
    assert_ne!(session.epoch(), epoch);
}

#[test]
fn events_follow_creation_deletion_and_recalculation() {
    let mut ctx = TestContext::new();
    let iron = ctx.item("iron");
    let mut session = session(ctx);

    let supplier = session.create_supplier_node(iron, ORIGIN);
    let consumer = session.create_consumer_node(iron, Point::new(30, 0));
    let events = session.take_events();
    assert!(events.contains(&SessionEvent::NodeAdded(supplier)));
    assert!(events.contains(&SessionEvent::NodeAdded(consumer)));
    assert!(events.contains(&SessionEvent::ValuesUpdated));

    let link = session.create_link(supplier, consumer, iron).expect("link");
    let events = session.take_events();
    assert!(events.contains(&SessionEvent::LinkAdded(link)));
    assert!(events.contains(&SessionEvent::NodeStateChanged(consumer)));
    assert_eq!(view(&session, consumer).state, NodeState::Clean);

    session.delete_link(link);
    assert!(session.take_events().contains(&SessionEvent::LinkRemoved(link)));
    session.delete_node(supplier);
    assert!(session.take_events().contains(&SessionEvent::NodeRemoved(supplier)));
    session.clear();
    assert_eq!(session.take_events(), [SessionEvent::Cleared]);
}

#[test]
fn pausing_skips_recalculation_until_resumed() {
    let mut session = chain();
    session.set_paused(true);
    session.take_events();
    let recipe = recipe_id(&session);

    session.recalculate();
    assert!(!session.take_events().contains(&SessionEvent::ValuesUpdated));
    assert_eq!(view(&session, recipe).actual_rate, 0.0);

    session.set_paused(false);
    assert!(session.take_events().contains(&SessionEvent::ValuesUpdated));
    assert!((view(&session, recipe).actual_rate - 10.0).abs() < 1e-6);
}

#[test]
fn a_session_over_an_existing_graph_shows_all_of_it() {
    let session = chain();

    let views = session.node_views(false);

    assert_eq!(views.len(), 3);
    assert_eq!(session.link_views().len(), 2);
    assert!(views.iter().any(|v| matches!(v.kind, NodeViewKind::Recipe(_))));
    assert!(views.iter().any(|v| matches!(v.kind, NodeViewKind::Supplier(_))));
    assert!(views.iter().any(|v| matches!(v.kind, NodeViewKind::Consumer(_))));
}

#[test]
fn a_loaded_document_has_view_models_for_everything() {
    let (builder, _) = simple_chain();
    let mut built = builder.build();
    let document = build_graph(&built.graph, &built.ctx.data);
    let mut graph = built.ctx.graph();
    let batch = load_graph(&mut graph, &mut built.ctx.data, &document, true).expect("loads");

    let session = Session::new(graph, Arc::new(built.ctx.data));

    assert_eq!(session.node_views(false).len(), batch.nodes.len());
    assert_eq!(session.link_views().len(), batch.links.len());
    for id in batch.nodes {
        assert!(session.node_view(id, false).is_some(), "node {id:?}");
    }
}

#[test]
fn every_node_kind_has_its_own_view() {
    let mut ctx = TestContext::new();
    let ore = ctx.item("ore");
    let plate = ctx.item("plate");
    let rotten = ctx.item("rotten");
    let seed = ctx.item("seed");
    let crop = ctx.item("crop");
    ctx.data[ore.item].spoil_result = Some(rotten.item);
    ctx.data[ore.item].spoilage_times.insert(ctx.quality, 60.0);
    let mut process = PlantProcess::new("test-plant-seed");
    process.seed = Some(seed.item);
    process.add_product(crop.item, 1.0);
    let process = ctx.data.insert_plant_process(process);
    ctx.data[seed.item].plant_result = Some(process);
    let recipe = ctx.recipe("test-recipe");
    ctx.data
        .recipe_add_ingredient(recipe, ore.item, 1.0, f64::NAN, f64::NAN);
    ctx.data.recipe_add_product(recipe, plate.item, 1.0, 0.0, f64::NAN);
    let quality = ctx.quality;
    let mut session = session(ctx);

    let supplier = session.create_supplier_node(ore, ORIGIN);
    let consumer = session.create_consumer_node(ore, Point::new(50, 0));
    let passthrough = session.create_passthrough_node(ore, Point::new(100, 0));
    let recipe = session
        .create_recipe_node(RecipeQualityPair::new(recipe, quality), Point::new(150, 0))
        .expect("recipe node");
    let spoil = session.create_spoil_node(ore, rotten.item, ORIGIN);
    let plant = session.create_plant_node(process, quality, ORIGIN).expect("plant node");

    assert!(matches!(view(&session, supplier).kind, NodeViewKind::Supplier(_)));
    assert!(matches!(view(&session, consumer).kind, NodeViewKind::Consumer(_)));
    let passthrough = view(&session, passthrough);
    assert!(matches!(passthrough.kind, NodeViewKind::Passthrough { .. }));
    assert_eq!(passthrough.width, 72);
    assert!(matches!(view(&session, recipe).kind, NodeViewKind::Recipe(_)));
    assert!(matches!(view(&session, spoil).kind, NodeViewKind::Spoil { .. }));
    assert!(matches!(view(&session, plant).kind, NodeViewKind::Plant { .. }));
}

#[test]
fn location_and_direction_reach_the_view() {
    let mut ctx = TestContext::new();
    let iron = ctx.item("iron");
    let mut session = session(ctx);
    let id = session.create_supplier_node(iron, ORIGIN);

    session.set_location(id, Point::new(12, 34));
    session.set_direction(id, NodeDirection::Down);

    let node = view(&session, id);
    assert_eq!(node.location, Point::new(12, 34));
    assert_eq!(node.direction, NodeDirection::Down);
}

#[test]
fn recipe_commands_only_work_on_recipe_nodes() {
    let mut session = chain();
    let recipe = recipe_id(&session);
    let other = session
        .graph()
        .nodes()
        .find(|n| matches!(n.kind(), NodeKind::Supplier(_)))
        .map(|n| n.id())
        .expect("supplier");

    assert!(session.set_low_priority(recipe, true).is_ok());
    assert!(session.set_low_priority(other, true).is_err());
}

#[test]
fn recipe_view_matches_the_node() {
    let session = chain();
    let id = recipe_id(&session);
    let data = session.data();
    let graph = session.graph();
    let NodeKind::Recipe(node) = graph[id].kind() else {
        panic!("recipe node")
    };
    let rate = graph.rate_unit.multiplier();

    let NodeViewKind::Recipe(recipe) = view(&session, id).kind else {
        panic!("recipe view")
    };

    assert_eq!(recipe.recipe, node.recipe());
    assert_eq!(recipe.assembler_speed, node.assembler_speed(data, rate));
    assert_eq!(
        recipe.assembler_energy_consumption,
        node.assembler_energy_consumption(data)
    );
    assert_eq!(recipe.consumption_multiplier, node.consumption_multiplier(data));
    assert_eq!(recipe.speed_multiplier, node.speed_multiplier(data, rate));
    assert_eq!(recipe.productivity_multiplier, node.productivity_bonus(data) + 1.0);
    assert_eq!(Some(recipe.totals), graph.recipe_totals(data, id));
}

#[test]
fn solved_views_show_rates_and_link_throughput() {
    let mut session = chain();
    session.recalculate();

    for link in session.link_views() {
        assert!((link.throughput - session.graph().link_throughput(link.id)).abs() < 1e-6);
        assert!((link.throughput - 10.0).abs() < 1e-6);
    }
    let node = view(&session, recipe_id(&session));
    assert_eq!(node.inputs[0].text, "10");
    assert_eq!(node.outputs[0].text, "10");
    assert_eq!(node.width, 144);
    assert_eq!(node.height, 144);
}

#[test]
fn recipe_tabs_carry_the_rate_of_one_machine_and_other_nodes_none() {
    let mut session = chain();
    session.recalculate();
    let id = recipe_id(&session);
    let machines = session.graph().actual_set_value(session.data(), id);
    assert!(machines > 0.0);

    let node = view(&session, id);
    for tab in node.inputs.iter().chain(&node.outputs) {
        assert_eq!(tab.per_machine_rate, Some(tab.rate / machines));
    }
    for other in session.node_views(false).iter().filter(|n| n.id != id) {
        for tab in other.inputs.iter().chain(&other.outputs) {
            assert_eq!(tab.per_machine_rate, None);
        }
    }
}

#[test]
fn nodes_without_buildings_have_no_per_machine_rate() {
    let mut ctx = TestContext::new();
    let ore = ctx.item("ore");
    let rotten = ctx.item("rotten");
    let seed = ctx.item("seed");
    let crop = ctx.item("crop");
    ctx.data[ore.item].spoil_result = Some(rotten.item);
    ctx.data[ore.item].spoilage_times.insert(ctx.quality, 60.0);
    let mut process = PlantProcess::new("test-plant-seed");
    process.seed = Some(seed.item);
    process.add_product(crop.item, 1.0);
    let process = ctx.data.insert_plant_process(process);
    ctx.data[seed.item].plant_result = Some(process);
    let quality = ctx.quality;
    let mut session = session(ctx);

    let ids = [
        session.create_supplier_node(ore, ORIGIN),
        session.create_consumer_node(ore, ORIGIN),
        session.create_passthrough_node(ore, ORIGIN),
        session.create_spoil_node(ore, rotten.item, ORIGIN),
        session.create_plant_node(process, quality, ORIGIN).expect("plant node"),
    ];
    for id in ids {
        // A real rate, so a None comes from the kind of node.
        session.graph.set_solved_rate(id, 2.0);
        let node = view(&session, id);
        assert!(node.inputs.iter().chain(&node.outputs).any(|tab| tab.rate > 0.0));
        for tab in node.inputs.iter().chain(&node.outputs) {
            assert_eq!(tab.per_machine_rate, None);
        }
    }
}

#[test]
fn drills_skip_their_output_tabs_only() {
    let mut ctx = TestContext::new();
    let ore = ctx.item("ore");
    let plate = ctx.item("plate");
    let recipe = ctx.recipe("mine");
    ctx.data
        .recipe_add_ingredient(recipe, ore.item, 1.0, f64::NAN, f64::NAN);
    ctx.data.recipe_add_product(recipe, plate.item, 1.0, 0.0, f64::NAN);
    let drill = *ctx.data.assemblers().values().next().expect("assembler");
    ctx.data[drill].kind = EntityKind::Miner;
    let quality = ctx.quality;
    let mut session = session(ctx);
    let id = session
        .create_recipe_node(RecipeQualityPair::new(recipe, quality), ORIGIN)
        .expect("recipe node");
    session.graph.set_solved_rate(id, 3.0);
    let machines = session.graph().actual_set_value(session.data(), id);
    assert!(machines > 0.0);

    let node = view(&session, id);
    assert!(!node.inputs.is_empty() && !node.outputs.is_empty());
    for tab in &node.inputs {
        assert_eq!(tab.per_machine_rate, Some(tab.rate / machines));
    }
    for tab in &node.outputs {
        assert_eq!(tab.per_machine_rate, None);
    }
}

#[test]
fn view_errors_and_warnings_are_the_nodes() {
    let mut session = chain();
    session.recalculate();

    for node in session.node_views(false) {
        let domain = &session.graph()[node.id];
        assert_eq!(node.errors, domain.errors(session.data()));
        assert_eq!(node.warnings, domain.warnings(session.data()));
    }
}
