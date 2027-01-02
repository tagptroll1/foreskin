//! The MCP server driven in-process, line by line, on the bundled Vanilla preset.

mod common;

use std::collections::BTreeMap;

use common::{Client, node, number};
use foreskin_app::loading::DEFAULT_PRESET;
use foreskin_graph::save::read_viewer;
use serde_json::{Value, json};

const SPEC_TOOLS: [&str; 16] = [
    "list_presets",
    "new_graph",
    "open_graph",
    "save_graph",
    "search_items",
    "search_recipes",
    "get_graph",
    "add_node",
    "add_link",
    "delete_nodes",
    "delete_link",
    "auto_connect",
    "set_node",
    "set_recipe_node",
    "apply_fix",
    "solve",
];
const PERF_TOOLS: [&str; 3] = ["perf_stats", "perf_benchmark", "perf_scale_graph"];
/// All but `load_preset`, which is slow.
const BENCHMARKS: [&str; 6] = ["solve", "node_views", "link_views", "serialize", "parse", "dirty_check"];

#[test]
fn initialize_and_list_tools() {
    let mut client = Client::start();
    let params = json!({"protocolVersion": "2025-06-18", "capabilities": {}});
    let reply = client.request("initialize", params);
    let result = &reply["result"];
    assert_eq!(result["protocolVersion"], "2025-06-18");
    assert!(result["capabilities"]["tools"].is_object());
    assert_eq!(result["serverInfo"]["name"], "foreskin");
    assert!(result["serverInfo"]["version"].is_string());

    let initialized = r#"{"jsonrpc": "2.0", "method": "notifications/initialized"}"#;
    assert_eq!(client.send(initialized), None);
    assert_eq!(client.request("ping", json!({}))["result"], json!({}));

    let reply = client.request("tools/list", json!({}));
    let tools = reply["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|tool| tool["name"].as_str().unwrap()).collect();
    let expected: Vec<&str> = SPEC_TOOLS.iter().chain(&PERF_TOOLS).copied().collect();
    assert_eq!(names, expected);
    for tool in tools {
        assert!(!tool["description"].as_str().unwrap().is_empty());
        let schema = &tool["inputSchema"];
        assert_eq!(schema["type"], "object", "{}", tool["name"]);
        assert!(schema["properties"].is_object());
        for required in schema["required"].as_array().unwrap() {
            assert!(schema["properties"].get(required.as_str().unwrap()).is_some());
        }
    }
}

#[test]
fn protocol_errors() {
    let mut client = Client::start();
    let reply = client.request("no/such/method", json!({}));
    assert_eq!(reply["error"]["code"], -32601);

    let reply: Value = serde_json::from_str(&client.send("{not json").unwrap()).unwrap();
    assert_eq!(reply["error"]["code"], -32700);
    assert_eq!(reply["id"], Value::Null);

    // Notifications get no reply, whatever they are.
    let notification = r#"{"jsonrpc": "2.0", "method": "no/such/notification"}"#;
    assert_eq!(client.send(notification), None);
    assert_eq!(client.send("   "), None);

    let params = json!({"name": "no_such_tool", "arguments": {}});
    let reply = client.request("tools/call", params);
    assert_eq!(reply["error"]["code"], -32602);
    // The server still answers.
    assert!(client.request("ping", json!({}))["result"].is_object());
}

/// A consumer of 10 gears per unit, fed by a gear recipe, fed by an iron plate supplier.
fn gear_graph(client: &mut Client) -> (i64, i64, i64) {
    client.ok("new_graph", json!({"preset": DEFAULT_PRESET}));
    let consumer = client.add(json!({"kind": "consumer", "item": "iron-gear-wheel"}));
    let rate = json!({"id": consumer, "rate_type": "manual", "rate": 10});
    client.ok("set_node", rate);
    let link = json!({"node": consumer, "side": "input", "item": "iron-gear-wheel"});
    let params = json!({"kind": "recipe", "recipe": "iron-gear-wheel", "connect": link});
    let added = client.ok("add_node", params);
    assert!(added["link_id"].is_u64());
    let recipe = added["node"]["id"].as_i64().unwrap();
    let link = json!({"node": recipe, "side": "input", "item": "iron-plate"});
    let supplier = client.add(json!({"kind": "supplier", "item": "iron-plate", "connect": link}));
    (consumer, recipe, supplier)
}

#[test]
fn build_and_solve_gears() {
    let mut client = Client::start();
    let (consumer, recipe, supplier) = gear_graph(&mut client);
    let graph = client.ok("solve", json!({}));

    assert_eq!(graph["solve_errors"], json!([]));
    assert!(graph["rate_unit"].as_str().unwrap().starts_with("per "));
    assert_eq!(graph["links"].as_array().unwrap().len(), 2);
    let gears = number(&node(&graph, consumer)["actual_rate"]);
    let plates = number(&node(&graph, supplier)["actual_rate"]);
    assert!((gears - 10.0).abs() < 1e-6, "gears {gears}");
    assert!((plates - 2.0 * gears).abs() < 1e-6, "plates {plates}, gears {gears}");
    let recipe_node = node(&graph, recipe);
    assert_eq!(recipe_node["kind"], "recipe");
    assert_eq!(recipe_node["recipe"], "iron-gear-wheel");
    assert!(number(&recipe_node["building_count"]) > 0.0);
    // Placed a row apart, upstream below.
    let y = |id: i64| node(&graph, id)["y"].as_i64().unwrap();
    assert!(y(consumer) < y(recipe) && y(recipe) < y(supplier));
}

#[test]
fn search_finds_items_and_recipes() {
    let mut client = Client::start();
    client.ok("new_graph", json!({}));
    let items = client.ok("search_items", json!({"query": "Iron Gear", "limit": 5}));
    assert_eq!(items["items"][0]["name"], "iron-gear-wheel");

    let recipes = client.ok("search_recipes", json!({"product": "iron-gear-wheel"}));
    let recipe = &recipes["recipes"][0];
    assert_eq!(recipe["name"], "iron-gear-wheel");
    let ingredients = json!([{"item": "iron-plate", "amount": 2.0}]);
    assert_eq!(recipe["ingredients"], ingredients);
    assert!(!recipe["crafting_machines"].as_array().unwrap().is_empty());
    let params = json!({"ingredient": "iron-gear-wheel", "query": "belt"});
    let users = client.ok("search_recipes", params);
    assert!(number(&users["total_matches"]) > 0.0);
}

#[test]
fn recipe_node_modules() {
    let mut client = Client::start();
    let (_, recipe, _) = gear_graph(&mut client);
    let params = json!({"id": recipe, "assembler": "assembling-machine-2"});
    let before = client.ok("set_recipe_node", params);
    assert_eq!(before["node"]["assembler"], "assembling-machine-2");
    let speed = number(&before["node"]["speed_multiplier"]);

    let params = json!({"id": recipe, "modules": [{"name": "speed-module"}]});
    client.ok("set_recipe_node", params);
    let graph = client.ok("get_graph", json!({}));
    let gears = node(&graph, recipe);
    let modules = json!([{"name": "speed-module", "quality": "normal"}]);
    assert_eq!(gears["modules"], modules);
    assert!(number(&gears["speed_multiplier"]) > speed);

    // Iron chests do not take productivity.
    let chest = client.add(json!({"kind": "recipe", "recipe": "iron-chest"}));
    let params = json!({"id": chest, "assembler": "assembling-machine-2"});
    client.ok("set_recipe_node", params);
    let params = json!({"id": chest, "modules": [{"name": "productivity-module"}]});
    let error = client.error("set_recipe_node", params);
    assert!(error.contains("not allowed"), "{error}");
    // The allowed modules are named.
    assert!(error.contains("speed-module"), "{error}");
    let params = json!({"id": recipe, "assembler": "stone-furnace"});
    let error = client.error("set_recipe_node", params);
    assert!(error.contains("assembling-machine-2"), "{error}");
}

/// Nodes by location (unique in the test graph) with kind, item or recipe and rate; links
/// by item and rate.
fn summary(graph: &Value) -> (BTreeMap<(i64, i64), String>, Vec<String>) {
    let nodes = graph["nodes"].as_array().unwrap();
    let nodes = nodes.iter().map(|node| {
        let name = node.get("recipe").unwrap_or(&node["item"]);
        let text = format!("{} {name} {:.6}", node["kind"], number(&node["actual_rate"]));
        ((node["x"].as_i64().unwrap(), node["y"].as_i64().unwrap()), text)
    });
    let links = graph["links"].as_array().unwrap();
    let mut links: Vec<String> = links
        .iter()
        .map(|link| format!("{} {:.6}", link["item"], number(&link["rate"])))
        .collect();
    links.sort();
    (nodes.collect(), links)
}

#[test]
fn save_and_open_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let mut client = Client::start();
    gear_graph(&mut client);
    let before = client.ok("solve", json!({}));

    let target = dir.path().join("gears");
    let saved = client.ok("save_graph", json!({"path": target.to_str().unwrap()}));
    let path = saved["path"].as_str().unwrap();
    assert!(path.ends_with("gears.fjson"), "{path}");
    let document = read_viewer(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(document.graph.nodes.len(), 3);

    let opened = client.ok("open_graph", json!({"path": path}));
    assert_eq!(opened["nodes"], 3);
    assert_eq!(opened["links"], 2);
    assert_eq!(opened["warnings"], json!([]));
    let after = client.ok("solve", json!({}));
    assert_eq!(summary(&after), summary(&before));
    assert_eq!(after["path"], path);
    // Saving again needs no path.
    assert_eq!(client.ok("save_graph", json!({}))["path"], path);
}

#[test]
fn new_graph_reuses_the_preset_data() {
    let mut client = Client::start();
    gear_graph(&mut client);
    let loaded = client.ok("perf_stats", json!({}))["last_preset_load"].clone();
    assert!(loaded.is_object(), "{loaded}");

    // A reload would record a new duration.
    client.ok("new_graph", json!({"preset": DEFAULT_PRESET}));
    assert_eq!(client.ok("perf_stats", json!({}))["last_preset_load"], loaded);
}

#[test]
fn failed_open_keeps_the_open_graph() {
    let dir = tempfile::tempdir().unwrap();
    let mut client = Client::start();
    gear_graph(&mut client);
    let target = dir.path().join("gears");
    let saved = client.ok("save_graph", json!({"path": target.to_str().unwrap()}));
    let path = saved["path"].as_str().unwrap();

    // Parses, but cannot be loaded: the assembler is not among the included ones.
    let mut json: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let nodes = json["ProductionGraph"]["Nodes"].as_array_mut().unwrap();
    let recipe = nodes.iter_mut().find(|node| node.get("Assembler").is_some()).unwrap();
    recipe["Assembler"] = json!("no-such-assembler");
    let broken = dir.path().join("broken.fjson");
    std::fs::write(&broken, json.to_string()).unwrap();

    // A new graph with unsaved changes, its preset data still unchanged.
    gear_graph(&mut client);
    client.add(json!({"kind": "supplier", "item": "copper-plate"}));
    let error = client.error("open_graph", json!({"path": broken.to_str().unwrap()}));
    assert!(error.contains("no-such-assembler"), "{error}");
    let graph = client.ok("get_graph", json!({}));
    assert_eq!(graph["nodes"].as_array().unwrap().len(), 4);
    assert_eq!(graph["links"].as_array().unwrap().len(), 2);

    let opened = client.ok("open_graph", json!({"path": path}));
    assert_eq!(opened["nodes"], 3);
}

#[test]
fn tool_errors_keep_the_server_working() {
    let mut client = Client::start();
    let error = client.error("get_graph", json!({}));
    assert!(error.contains("new_graph"), "{error}");
    let params = json!({"kind": "supplier", "item": "iron-plate"});
    assert!(client.error("add_node", params).contains("new_graph"));
    let params = json!({"preset": "No such preset"});
    assert!(client.error("new_graph", params).contains(DEFAULT_PRESET));

    client.ok("new_graph", json!({}));
    let params = json!({"kind": "recipe", "recipe": "no-such-recipe"});
    let error = client.error("add_node", params);
    assert!(error.contains("Unknown recipe 'no-such-recipe'"), "{error}");
    let error = client.error("set_node", json!({"id": 999, "rate": 1}));
    assert!(error.contains("No node with id 999"), "{error}");
    assert!(client.error("delete_link", json!({"id": 5})).contains("No link"));
    let error = client.error("add_node", json!({"kind": "rocket"}));
    assert!(error.contains("Unknown kind"), "{error}");
    assert!(client.error("set_node", json!({"id": "one"})).contains("integer"));

    let consumer = client.add(json!({"kind": "consumer", "item": "iron-gear-wheel"}));
    let error = client.error("apply_fix", json!({"id": consumer, "fix": "Do magic"}));
    assert!(error.contains("not offered"), "{error}");
    let graph = client.ok("get_graph", json!({}));
    assert_eq!(graph["nodes"].as_array().unwrap().len(), 1);
}

#[test]
fn edits_links_and_deletes() {
    let mut client = Client::start();
    let (consumer, recipe, supplier) = gear_graph(&mut client);
    client.ok("delete_nodes", json!({"ids": [supplier]}));
    let other = client.add(json!({"kind": "supplier", "item": "iron-plate", "x": 600, "y": 600}));
    let made = client.ok("auto_connect", json!({}));
    assert_eq!(made["links_made"], 1);

    let graph = client.ok("get_graph", json!({}));
    let links = graph["links"].as_array().unwrap();
    let link = links.iter().find(|link| link["from"] == other).unwrap();
    client.ok("delete_link", json!({"id": link["id"]}));
    let params = json!({"from": other, "to": recipe, "item": "iron-plate"});
    assert!(client.ok("add_link", params)["link_id"].is_u64());

    let params = json!({"id": consumer, "x": 50, "direction": "down", "key_node": true});
    let moved = client.ok("set_node", params);
    assert_eq!(moved["node"]["x"], 50);
    assert_eq!(moved["node"]["direction"], "down");
    assert_eq!(moved["node"]["key_node"], true);
    let error = client.error("set_node", json!({"id": consumer, "low_priority": true}));
    assert!(error.contains("not a recipe node"), "{error}");
}

#[test]
fn performance_probes() {
    let mut client = Client::start();
    gear_graph(&mut client);
    let stats = client.ok("perf_stats", json!({}));
    assert_eq!(stats["graph"]["nodes"], 3);
    let calls = stats["tool_calls"].as_array().unwrap();
    let adds = calls.iter().find(|call| call["tool"] == "add_node").unwrap();
    assert_eq!(adds["count"], 3);
    assert!(number(&stats["last_preset_load"]["ms"]) > 0.0);

    for operation in BENCHMARKS {
        let params = json!({"operation": operation, "iterations": 3});
        let result = client.ok("perf_benchmark", params);
        assert_eq!(result["iterations"], 3, "{operation}");
        let wall = &result["wall_ms"];
        assert!(number(&wall["max"]) >= number(&wall["min"]));
    }
    let error = client.error("perf_benchmark", json!({"operation": "everything"}));
    assert!(error.contains("load_preset"), "{error}");

    let scaled = client.ok("perf_scale_graph", json!({"copies": 2}));
    assert_eq!(scaled["graph"], json!({"nodes": 9, "links": 6}));
    let graph = client.ok("solve", json!({}));
    assert_eq!(graph["solve_errors"], json!([]));
}
