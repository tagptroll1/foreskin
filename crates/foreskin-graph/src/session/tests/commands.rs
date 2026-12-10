//! Adding from a chooser (`AddDisconnectedRecipe_CreatesRecipeNode_WithoutBaseItem`), the
//! clipboard, node options and selection commands.

use foreskin_data::model::{PlantProcess, RecipeId};
use serde_json::Value;

use super::super::{Connect, Grid, NewNode, PasteSelection, SessionError};
use super::{ORIGIN, chain, session, view};
use crate::links::LinkType;
use crate::nodes::{NodeDirection, NodeId, NodeKind, Point};
use crate::quality::RecipeQualityPair;
use crate::save::{Annotation, TextAnnotation, read_graph_payload};
use crate::test_util::TestContext;

fn ore_to_plate(ctx: &mut TestContext) -> RecipeId {
    let ore = ctx.item("ore").item;
    let plate = ctx.item("plate").item;
    let recipe = ctx.recipe("test-disconnected-recipe");
    ctx.data.recipe_add_ingredient(recipe, ore, 1.0, f64::NAN, f64::NAN);
    ctx.data.recipe_add_product(recipe, plate, 1.0, 0.0, f64::NAN);
    recipe
}

#[test]
fn a_disconnected_recipe_needs_no_base_item() {
    let mut ctx = TestContext::new();
    let recipe = RecipeQualityPair::new(ore_to_plate(&mut ctx), ctx.quality);
    let mut session = session(ctx);

    let id = session
        .add_node(
            NewNode::Recipe(recipe),
            None,
            Connect::Disconnected,
            Point::new(200, 150),
            NodeDirection::Up,
        )
        .expect("added");

    assert_eq!(session.graph().nodes().count(), 1);
    assert!(matches!(session.graph()[id].kind(), NodeKind::Recipe(_)));
}

#[test]
fn a_node_added_from_a_link_is_connected_and_turned() {
    let mut ctx = TestContext::new();
    let iron = ctx.item("iron");
    let mut session = session(ctx);
    let origin = session.create_supplier_node(iron, ORIGIN);

    let id = session
        .add_node(
            NewNode::Consumer(iron),
            Some(iron),
            Connect::Consumer(origin),
            Point::new(0, -200),
            NodeDirection::Down,
        )
        .expect("added");

    let node = view(&session, id);
    assert_eq!(node.direction, NodeDirection::Down);
    let link = session.link_view(node.inputs[0].links[0]).expect("link");
    assert_eq!(link.supplier, origin);
}

#[test]
fn copy_and_paste_recreate_the_selection_around_the_origin() {
    let mut session = chain();
    let ids: Vec<NodeId> = session.graph().nodes().map(|n| n.id()).collect();
    for (index, &id) in ids.iter().enumerate() {
        session.set_location(id, Point::new(100 * index as i32, 0));
    }
    let note = Annotation::Text(TextAnnotation {
        text: "note".to_string(),
        x: 7,
        y: 9,
        ..TextAnnotation::default()
    });

    let json = session.copy(&ids, std::slice::from_ref(&note));

    let root: Value = serde_json::from_str(&json).expect("JSON");
    assert_eq!(root["Object"], "ProductionGraph");
    assert_eq!(root["Annotations"][0]["Type"], "Text");
    let pasted = session
        .paste(&json, Point::new(1000, 500), Grid::default())
        .expect("pastes");
    assert_eq!(pasted.nodes.len(), 3);
    assert_eq!(session.graph().nodes().count(), 6);
    assert_eq!(session.graph().links().count(), 4);
    assert_eq!(session.graph()[pasted.nodes[0]].location, Point::new(900, 500));
    assert_eq!(session.graph()[pasted.nodes[2]].location, Point::new(1100, 500));
    let Annotation::Text(moved) = &pasted.annotations[0] else {
        panic!("text annotation")
    };
    assert_eq!((moved.x, moved.y), (1000, 500));
}

#[test]
fn paste_snaps_the_offset_to_the_grid() {
    let mut session = chain();
    let ids: Vec<NodeId> = session.graph().nodes().map(|n| n.id()).collect();
    let json = session.copy(&ids, &[]);
    let grid = Grid { unit: 24, show: true };

    let pasted = session.paste(&json, Point::new(35, -37), grid).expect("pastes");

    assert_eq!(session.graph()[pasted.nodes[0]].location, Point::new(24, -48));
}

#[test]
fn cut_removes_the_selection_and_other_text_is_refused() {
    let mut session = chain();
    let ids: Vec<NodeId> = session.graph().nodes().map(|n| n.id()).collect();

    let json = session.cut(&ids, &[]);

    assert_eq!(session.graph().nodes().count(), 0);
    assert!(matches!(
        session.paste("hello", ORIGIN, Grid::default()),
        Err(SessionError::Save(_))
    ));
    session.paste(&json, ORIGIN, Grid::default()).expect("pastes");
    assert_eq!(session.graph().nodes().count(), 3);
}

#[test]
fn key_node_status_is_copied() {
    let mut session = chain();
    let ids: Vec<NodeId> = session.graph().nodes().map(|n| n.id()).collect();
    session.set_key_node(ids[0], true);
    session.set_key_node_title(ids[0], "main");
    let json = session.copy_key_node(ids[0]).expect("copied");

    assert!(session.paste_key_node(&ids[1..], &json));

    assert_eq!(view(&session, ids[2]).key_node_title, "main");
    assert!(!session.paste_key_node(&ids, "{}"));
}

#[test]
fn nodes_of_every_kind_are_marked_completed() {
    let mut ctx = TestContext::new();
    let recipe = RecipeQualityPair::new(ore_to_plate(&mut ctx), ctx.quality);
    let (iron, rust) = (ctx.item("iron"), ctx.item("rust").item);
    let seed = ctx.item("seed");
    let mut tree = PlantProcess::new("tree");
    tree.seed = Some(seed.item);
    let tree = ctx.data.insert_plant_process(tree);
    ctx.data[seed.item].plant_result = Some(tree);
    let quality = ctx.quality;
    let mut session = session(ctx);
    let ids = [
        session.create_supplier_node(iron, ORIGIN),
        session.create_consumer_node(iron, ORIGIN),
        session.create_passthrough_node(iron, ORIGIN),
        session.create_recipe_node(recipe, ORIGIN).expect("node"),
        session.create_spoil_node(iron, rust, ORIGIN),
        session.create_plant_node(tree, quality, ORIGIN).expect("node"),
    ];
    assert!(ids.iter().all(|&id| !view(&session, id).completed));

    session.set_completed(&ids, true);
    assert!(ids.iter().all(|&id| view(&session, id).completed));

    session.set_completed(&ids[1..], false);
    let done: Vec<bool> = ids.iter().map(|&id| view(&session, id).completed).collect();
    assert_eq!(done, [true, false, false, false, false, false]);
}

#[test]
fn pasted_and_imported_nodes_are_not_completed() {
    let mut session = chain();
    let ids: Vec<NodeId> = session.graph().nodes().map(|n| n.id()).collect();
    session.set_completed(&ids, true);
    let json = session.copy(&ids, &[]);
    assert!(json.contains("\"Completed\""), "{json}");

    let pasted = session.paste(&json, ORIGIN, Grid::default()).expect("pastes");
    let document = read_graph_payload(&json).expect("reads");
    let imported = session
        .import(&document, ORIGIN, Grid::default(), true)
        .expect("imports");

    assert_eq!((pasted.nodes.len(), imported.len()), (3, 3));
    for id in pasted.nodes.into_iter().chain(imported) {
        assert!(!view(&session, id).completed);
    }
    // The originals stay as they were.
    assert!(ids.iter().all(|&id| view(&session, id).completed));
}

#[test]
fn assembler_options_are_pasted_to_other_nodes() {
    let mut ctx = TestContext::new();
    let recipe = RecipeQualityPair::new(ore_to_plate(&mut ctx), ctx.quality);
    let mut session = session(ctx);
    session.update(|graph, _| graph.enable_extra_productivity_for_non_miners = true);
    let source = session.create_recipe_node(recipe, ORIGIN).expect("node");
    let target = session.create_recipe_node(recipe, ORIGIN).expect("node");
    session
        .edit_recipe(source, |_, node, _| node.set_extra_productivity_bonus(0.5))
        .expect("edit");
    let json = session.copy_node_options(source).expect("copied");
    let options = session.read_node_options(&json).expect("options");

    let available = session.paste_availability(&[target], &options);
    assert!(available.assembler && available.extra_productivity_non_miners);
    assert!(!available.fuel && !available.modules && !available.beacon);
    session.paste_node_options(&[target], &options, PasteSelection::default());

    let NodeKind::Recipe(node) = session.graph()[target].kind() else {
        panic!("recipe node")
    };
    assert_eq!(node.extra_productivity_bonus(), 0.5);
}

#[test]
fn selection_commands_move_align_flip_and_extend() {
    let mut ctx = TestContext::new();
    let iron = ctx.item("iron");
    let mut session = session(ctx);
    let id = session.create_passthrough_node(iron, Point::new(10, 10));

    session.move_nodes(&[id], Point::new(3, -3));
    session.align_nodes(&[id], Grid { unit: 12, show: true });
    assert_eq!(session.graph()[id].location, Point::new(12, 12));
    session.flip_nodes(&[id]);
    assert_eq!(session.graph()[id].direction, NodeDirection::Down);

    let added = session
        .add_passthrough_nodes(&[id], LinkType::Input, Point::new(0, 100), false, None)
        .expect("added");

    let node = &session.graph()[added[0]];
    assert_eq!(node.location, Point::new(12, 160));
    assert_eq!(view(&session, id).inputs[0].links.len(), 1);
}
