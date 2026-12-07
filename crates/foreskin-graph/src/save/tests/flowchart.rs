//! `FlowchartLoadTests.cs`, the flowchart test of `GraphSaveSerializerTests.cs`, and the round
//! trip of the sample file.

use std::collections::HashMap;
use std::path::PathBuf;

use foreskin_data::load::{LoadOptions, Preset, load_preset, test_preset};
use foreskin_data::model::{DataCache, NameMap};
use serde_json::Value;

use super::super::*;
use super::{fixture, json};
use crate::graph::Graph;
use crate::nodes::NodeKind;

const PRESET: &str = "Factorio 2.0 Space Age";
const UNORDERED_VIEWER_LISTS: [&str; 5] = [
    "IncludedMods",
    "EnabledRecipes",
    "EnabledAssemblers",
    "EnabledModules",
    "EnabledBeacons",
];
const UNORDERED_GRAPH_LISTS: [&str; 4] = [
    "IncludedItems",
    "IncludedRecipes",
    "IncludedAssemblers",
    "IncludedModules",
];

fn preset() -> Preset {
    let presets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/presets");
    Preset::new(PRESET, presets)
}

fn space_age() -> DataCache {
    let options = LoadOptions {
        load_icons: false,
        filter_recipes: true,
    };
    load_preset(&preset(), options, |_, _| {}).expect("bundled preset loads")
}

fn open(document: &ViewerDocument, data: &mut DataCache) -> (Graph, Batch) {
    let mut graph = Graph::new();
    apply_viewer_settings(&mut graph, data, document.ui.as_ref().expect("ui"), true);
    let batch = load_graph(&mut graph, data, &document.graph, true).expect("loads");
    (graph, batch)
}

/// Every value of `expected` is in `actual`. Foreman always writes the number and flag
/// properties; the sample file leaves unused ones out, so those may be extra if zero or false.
fn assert_same_values(path: &str, expected: &Value, actual: &Value) {
    match (expected, actual) {
        (Value::Object(expected), Value::Object(actual)) => {
            for (key, value) in expected {
                let other = actual.get(key).unwrap_or_else(|| panic!("{path}.{key} is gone"));
                assert_same_values(&format!("{path}.{key}"), value, other);
            }
            for (key, value) in actual {
                let unset = value.as_f64() == Some(0.0) || value.as_bool() == Some(false);
                assert!(expected.contains_key(key) || unset, "{path}.{key} was added: {value}");
            }
        }
        (Value::Array(expected), Value::Array(actual)) => {
            assert_eq!(expected.len(), actual.len(), "length of {path}");
            for (i, (a, b)) in expected.iter().zip(actual).enumerate() {
                assert_same_values(&format!("{path}[{i}]"), a, b);
            }
        }
        (Value::Number(a), Value::Number(b)) => assert_eq!(a.as_f64(), b.as_f64(), "{path}"),
        _ => assert_eq!(expected, actual, "{path}"),
    }
}

/// Removes what a graph does not keep: saved ids are renumbered in load order, and Foreman
/// does not define the order of the included and enabled lists.
fn normalize(root: &mut Value) {
    let sort = |list: &mut Value| {
        if let Some(list) = list.as_array_mut() {
            list.sort_by_key(Value::to_string);
        }
    };
    for key in UNORDERED_VIEWER_LISTS {
        sort(&mut root[key]);
    }
    let graph = &mut root["ProductionGraph"];

    let mut recipe_names = HashMap::new();
    for recipe in graph["IncludedRecipes"].as_array_mut().expect("recipes") {
        recipe_names.insert(recipe["RecipeID"].as_i64(), recipe["Name"].clone());
        recipe["RecipeID"] = 0.into();
    }
    let mut node_ids = HashMap::new();
    for (index, node) in graph["Nodes"].as_array_mut().expect("nodes").iter_mut().enumerate() {
        node_ids.insert(node["NodeID"].as_i64(), index);
        node["NodeID"] = index.into();
        if node["NodeType"] == 3 {
            node["RecipeID"] = recipe_names[&node["RecipeID"].as_i64()].clone();
        }
    }
    for link in graph["NodeLinks"].as_array_mut().expect("links") {
        for end in ["SupplierID", "ConsumerID"] {
            link[end] = node_ids[&link[end].as_i64()].into();
        }
    }
    for key in UNORDERED_GRAPH_LISTS {
        sort(&mut graph[key]);
    }
}

#[test]
fn flowchart_matches_the_preset_and_imports_every_node() {
    let document = read_viewer(&fixture("Flowchart.fjson")).expect("a viewer save");
    assert_eq!(document.version, SAVE_VERSION);
    assert_eq!(document.saved_preset_name.as_deref(), Some(PRESET));
    assert!(!document.graph.nodes.is_empty());

    let mut mods = NameMap::default();
    for (name, version) in &document.included_mods {
        mods.insert(name.as_str(), version.clone());
    }
    let qualities: Vec<String> = document.graph.included_qualities.iter().map(|q| q.0.clone()).collect();
    let errors = test_preset(
        &preset(),
        &mods,
        &document.graph.included_items,
        &qualities,
        &document.graph.included_recipes,
        &document.graph.included_plant_processes,
    )
    .expect("preset can be tested");
    assert_eq!(errors.missing_recipes, Vec::<String>::new());
    assert_eq!(errors.incorrect_recipes, Vec::<String>::new());
    assert_eq!(errors.missing_items, Vec::<String>::new());
    assert_eq!(errors.missing_mods, Vec::<String>::new());
    assert_eq!(errors.wrong_version_mods, Vec::<String>::new());

    let mut data = space_age();
    let (mut graph, batch) = open(&document, &mut data);

    assert_eq!(batch.nodes.len(), document.graph.nodes.len());
    assert_eq!(batch.links.len(), document.graph.links.len());
    // Like the C# test: solving must not fail the load; its outcome is not checked.
    let _ = graph.update_node_values(&data);
    assert!(graph.nodes().any(|n| matches!(n.kind(), NodeKind::Recipe(_))));
}

#[test]
fn flowchart_document_is_written_with_the_same_values() {
    let disk = fixture("Flowchart.fjson");
    let document = read_viewer(&disk).expect("reads");

    let written = write_viewer(&document, true);

    assert_eq!(read_viewer(&written).expect("reads again"), document);
    assert_same_values("$", &json(without_bom(&disk)), &json(&written));
}

#[test]
fn flowchart_graph_is_written_with_the_same_values() {
    let disk = fixture("Flowchart.fjson");
    let document = read_viewer(&disk).expect("reads");
    let mut data = space_age();
    let (mut graph, _) = open(&document, &mut data);
    let _ = graph.update_node_values(&data);
    let ui = document.ui.as_ref().expect("ui");
    let view = ViewState {
        view_offset: ui.view_offset,
        view_scale: ui.view_scale,
        ..ViewState::default()
    };

    let saved = build_viewer(&graph, &data, view.clone());
    let written = write_viewer(&saved, true);

    assert_eq!(written, write_viewer(&build_viewer(&graph, &data, view), true));
    let reread = read_viewer(&written).expect("reads again");
    assert_eq!(reread, saved);
    let (second, batch) = open(&reread, &mut data);
    assert_eq!(batch.nodes.len(), document.graph.nodes.len());
    assert_eq!(batch.links.len(), document.graph.links.len());
    assert_eq!(second.nodes().count(), graph.nodes().count());

    let (mut expected, mut actual) = (json(without_bom(&disk)), json(&written));
    normalize(&mut expected);
    normalize(&mut actual);
    assert_same_values("$", &expected, &actual);
}
