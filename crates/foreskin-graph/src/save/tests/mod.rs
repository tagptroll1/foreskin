//! `GraphSaveSerializerTests.cs`.

mod annotations;
mod flowchart;

use std::path::PathBuf;

use foreskin_data::model::DataObject;
use serde_json::Value;

use super::*;
use crate::nodes::{NodeId, NodeKind};
use crate::test_util::{BuiltData, TestContext, simple_chain};

fn fixture(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn chain() -> BuiltData {
    simple_chain().0.build()
}

fn chain_document(built: &BuiltData) -> GraphDocument {
    build_graph(&built.graph, &built.ctx.data)
}

fn chain_json(built: &BuiltData, indented: bool) -> String {
    write_graph(&chain_document(built), indented)
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).expect("valid JSON")
}

fn viewer(graph: GraphDocument) -> ViewerDocument {
    ViewerDocument {
        version: SAVE_VERSION,
        saved_preset_name: None,
        included_mods: Vec::new(),
        graph,
        ui: None,
        annotations: Vec::new(),
        annotation_dpi: 96,
    }
}

fn delete_all(built: &mut BuiltData) {
    let ids: Vec<NodeId> = built.graph.nodes().map(|n| n.id()).collect();
    for id in ids {
        built.graph.delete_node(&built.ctx.data, id).expect("node");
    }
}

fn load(built: &mut BuiltData, document: &GraphDocument) -> Batch {
    load_graph(&mut built.graph, &mut built.ctx.data, document, true).expect("loads")
}

fn recipe_node(built: &BuiltData) -> &crate::nodes::RecipeNode {
    built
        .graph
        .nodes()
        .find_map(|n| match n.kind() {
            NodeKind::Recipe(recipe) => Some(recipe.as_ref()),
            _ => None,
        })
        .expect("recipe node")
}

#[test]
fn serialized_graph_has_the_expected_shape() {
    let root = json(&chain_json(&chain(), false));
    assert_eq!(root["Version"], SAVE_VERSION);
    assert_eq!(root["Object"], "ProductionGraph");
    assert!(root["Nodes"].is_array());
    assert!(root["NodeLinks"].is_array());
    assert!(root["IncludedItems"].as_array().is_some_and(|items| items.len() >= 2));
}

#[test]
fn reading_matches_the_built_document() {
    let built = chain();
    let document = read_graph(&chain_json(&built, false)).expect("reads");
    assert_eq!(document, chain_document(&built));
    assert_eq!(document.nodes.len(), 3);
    assert_eq!(document.links.len(), 2);
    let has = |wanted: fn(&NodeData) -> bool| document.nodes.iter().any(|n| wanted(&n.data));
    assert!(has(|data| matches!(data, NodeData::Recipe(_))));
    assert!(has(|data| matches!(data, NodeData::Supplier { .. })));
    assert!(has(|data| matches!(data, NodeData::Consumer { .. })));
    assert!(document.solver.is_some());
    assert!(document.included_items.contains(&"Ore".to_string()));
    assert!(document.included_items.contains(&"Plate".to_string()));
}

#[test]
fn another_object_is_not_a_graph() {
    let mut root = json(&chain_json(&chain(), false));
    root["Object"] = "NotAProductionGraph".into();
    assert!(matches!(read_graph(&root.to_string()), Err(SaveError::Unsupported)));
}

#[test]
fn version_7_is_read_and_numbers_may_be_strings() {
    let built = chain();
    let mut root = json(&chain_json(&built, false));
    root["Version"] = 7.into();
    root["Nodes"][0]["NodeID"] = "0".into();
    let document = read_graph(&root.to_string()).expect("reads");
    assert_eq!(document.version, 7);
    assert_eq!(document.nodes, chain_document(&built).nodes);
}

#[test]
fn annotations_round_trip_through_a_viewer_document() {
    let mut original = viewer(chain_document(&chain()));
    original.annotations = vec![
        Annotation::Text(TextAnnotation {
            x: 100,
            y: 200,
            width: 150,
            height: 40,
            text: "Hello".to_string(),
            ..TextAnnotation::default()
        }),
        Annotation::Shape(ShapeAnnotation {
            x: 50,
            y: 60,
            width: 200,
            height: 100,
            shape_type: "Ellipse".to_string(),
            ..ShapeAnnotation::default()
        }),
    ];
    original.annotation_dpi = 120;

    let restored = read_viewer(&write_viewer(&original, false)).expect("reads");

    assert_eq!(restored.annotation_dpi, 120);
    assert_eq!(restored.annotations, original.annotations);
}

#[test]
fn a_graph_payload_may_be_a_viewer_file() {
    let text = write_viewer(&viewer(chain_document(&chain())), false);
    assert_eq!(read_graph_payload(&text).expect("reads").nodes.len(), 3);
}

#[test]
fn loads_from_a_document_and_from_its_json() {
    let mut built = chain();
    let document = chain_document(&built);
    delete_all(&mut built);

    let batch = load(&mut built, &document);
    assert_eq!((batch.nodes.len(), batch.links.len()), (3, 2));
    delete_all(&mut built);

    let fragment = read_graph(&write_graph(&document, false)).expect("reads");
    let batch = load(&mut built, &fragment);
    assert_eq!((batch.nodes.len(), batch.links.len()), (3, 2));
}

#[test]
fn serializing_twice_gives_the_same_text() {
    let built = chain();
    assert_eq!(chain_json(&built, true), chain_json(&built, true));
}

#[test]
fn round_trip_restores_nodes_links_and_solver_settings() {
    let mut built = chain();
    built.graph.pull_output_nodes = true;
    built.graph.pull_output_nodes_power = 42.0;
    built.graph.low_priority_power = 7.0;
    let document = chain_document(&built);
    delete_all(&mut built);
    built.graph.pull_output_nodes = false;
    built.graph.pull_output_nodes_power = 1.0;
    built.graph.low_priority_power = 2.0;

    let batch = load(&mut built, &document);

    assert_eq!((batch.nodes.len(), batch.links.len()), (3, 2));
    let kind = |i: usize| built.graph[batch.nodes[i]].kind();
    assert!(matches!(kind(0), NodeKind::Supplier(_)));
    assert!(matches!(kind(1), NodeKind::Recipe(_)));
    assert!(matches!(kind(2), NodeKind::Consumer(_)));
    assert!(built.graph.pull_output_nodes);
    assert_eq!(built.graph.pull_output_nodes_power, 42.0);
    assert_eq!(built.graph.low_priority_power, 7.0);
}

#[test]
fn completed_nodes_round_trip_and_others_are_saved_as_before() {
    let mut built = chain();
    let before = chain_json(&built, true);
    assert!(!before.contains("Completed"));
    let id = built.graph.nodes().map(|n| n.id()).nth(1).expect("node");

    built.graph.node_mut(id).expect("node").set_completed(true);
    let saved = chain_json(&built, false);
    let nodes = json(&saved)["Nodes"].clone();
    assert_eq!(nodes[1]["Completed"], Value::Bool(true));
    for other in [0, 2] {
        assert!(nodes[other].get("Completed").is_none());
    }

    built.graph.node_mut(id).expect("node").set_completed(false);
    assert_eq!(chain_json(&built, true), before);

    delete_all(&mut built);
    let batch = load(&mut built, &read_graph(&saved).expect("reads"));
    let done: Vec<bool> = batch.nodes.iter().map(|&id| built.graph[id].is_completed()).collect();
    assert_eq!(done, [false, true, false]);
}

#[test]
fn carrier_overrides_round_trip_keep_unknown_names_and_skip_missing_tabs() {
    use crate::links::LinkType;
    use crate::nodes::CarrierKind;

    let mut built = chain();
    let before = chain_json(&built, true);
    assert!(!before.contains("CarrierOverrides"));
    let id = built.graph.nodes().map(|n| n.id()).nth(1).expect("node");
    let node = built.graph.node(id).expect("node");
    let (input, output) = (node.inputs()[0], node.outputs()[0]);

    let node = built.graph.node_mut(id).expect("node");
    node.set_carrier(
        LinkType::Output,
        output,
        CarrierKind::Belt,
        Some("express-transport-belt"),
    );
    node.set_carrier(
        LinkType::Output,
        output,
        CarrierKind::Inserter,
        Some("mystery-inserter"),
    );
    // The node has no such output tab: not written.
    node.set_carrier(LinkType::Output, input, CarrierKind::Belt, Some("transport-belt"));
    let saved = chain_json(&built, false);
    let nodes = json(&saved)["Nodes"].clone();
    let list = nodes[1]["CarrierOverrides"].as_array().expect("list").clone();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["Side"], "Output");
    assert_eq!(list[0]["Belt"], "express-transport-belt");
    assert_eq!(list[0]["Inserter"], "mystery-inserter");
    for other in [0, 2] {
        assert!(nodes[other].get("CarrierOverrides").is_none());
    }

    delete_all(&mut built);
    let batch = load(&mut built, &read_graph(&saved).expect("reads"));
    let node = &built.graph[batch.nodes[1]];
    let found = node.carrier_override(LinkType::Output, output).expect("kept");
    assert_eq!(found.name(CarrierKind::Belt), Some("express-transport-belt"));
    assert_eq!(found.name(CarrierKind::Inserter), Some("mystery-inserter"));
    assert_eq!(built.graph[batch.nodes[0]].carrier_overrides().len(), 0);
}

#[test]
fn only_the_chosen_nodes_are_saved() {
    let mut built = chain();
    let recipe = built
        .graph
        .nodes()
        .find(|n| matches!(n.kind(), NodeKind::Recipe(_)))
        .map(|n| n.id())
        .expect("recipe node");
    built.graph.serialize_node_ids = Some([recipe].into());

    let root = json(&chain_json(&built, false));

    assert_eq!(root["Nodes"].as_array().map(Vec::len), Some(1));
    assert_eq!(root["NodeLinks"].as_array().map(Vec::len), Some(0));
}

#[test]
fn imported_nodes_can_be_centered_on_a_point() {
    let mut built = chain();
    let mut document = chain_document(&built);
    for (node, x) in document.nodes.iter_mut().zip([0, 30, 60]) {
        node.location = crate::nodes::Point::new(x, 10);
    }
    delete_all(&mut built);
    let batch = load(&mut built, &document);

    let offset = batch.import_offset(&built.graph, crate::nodes::Point::new(100, 100));
    batch.move_by(&mut built.graph, offset);

    assert_eq!(built.graph[batch.nodes[0]].location, crate::nodes::Point::new(70, 100));
    assert_eq!(built.graph[batch.nodes[2]].location, crate::nodes::Point::new(130, 100));
}

#[test]
fn objects_the_cache_lacks_are_loaded_as_missing() {
    let built = chain();
    let document = chain_document(&built);
    let mut ctx = TestContext::new();
    let mut graph = ctx.graph();

    let batch = load_graph(&mut graph, &mut ctx.data, &document, true).expect("loads");

    assert_eq!((batch.nodes.len(), batch.links.len()), (3, 2));
    assert!(ctx.data.missing_items().contains_key("Ore"));
    assert!(ctx.data.missing_assemblers().contains_key("§§test:assembler"));
    let written = build_graph(&graph, &ctx.data);
    assert!(written.included_recipes.iter().all(|r| r.is_missing));
    assert_eq!(written.included_items, document.included_items);
}

#[test]
fn node_copy_options_are_read_back() {
    let built = chain();
    let node = recipe_node(&built);
    let options = NodeCopyOptions::from_node(node).to_document(&built.ctx.data);

    let document = read_node_copy_options(&write_node_copy_options(&options, false)).expect("reads");

    let assembler = node.selected_assembler();
    assert_eq!(document.assembler, options.assembler);
    assert_eq!(document.assembler, built.ctx.data[assembler.assembler].name());
    assert_eq!(document.assembler_quality, built.ctx.data[assembler.quality].name());
}

#[test]
fn node_copy_options_restore_the_setup() {
    let built = chain();
    let original = NodeCopyOptions::from_node(recipe_node(&built));
    let document = original.to_document(&built.ctx.data);

    let restored = NodeCopyOptions::from_document(&built.ctx.data, &document).expect("resolves");

    assert_eq!(restored.assembler, original.assembler);
    assert_eq!(restored.neighbour_count, original.neighbour_count);
    assert_eq!(restored.extra_productivity_bonus, original.extra_productivity_bonus);
}

#[test]
fn key_node_clipboard_uses_the_tuple_keys() {
    let original = KeyNodeClipboard {
        key_node: true,
        title: "Main bus".to_string(),
    };
    let text = write_key_node_clipboard(&original, false);
    assert_eq!(text, r#"{"Item1":true,"Item2":"Main bus"}"#);
    assert_eq!(read_key_node_clipboard(&text), Some(original));
}

#[test]
fn a_legacy_save_version_is_rejected() {
    let text = fixture("Seablock chart.fjson");
    assert_eq!(json(without_bom(&text))["Version"], 4);
    assert!(matches!(read_viewer(&text), Err(SaveError::Unsupported)));
    assert!(matches!(read_graph_payload(&text), Err(SaveError::Unsupported)));
}
