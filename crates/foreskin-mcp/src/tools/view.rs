//! The `get_graph` payload: the session's node and link views with names instead of ids.

use foreskin_data::model::{DataCache, DataObject};
use foreskin_graph::graph::RateUnit;
use foreskin_graph::nodes::{NodeDirection, NodeState, RateType};
use foreskin_graph::quality::{ItemQualityPair, ModuleQualityPair};
use foreskin_graph::session::{Fix, LinkView, NodeView, NodeViewKind, RecipeView, Session, TabView};
use serde_json::{Value, json};

use crate::server::OpenGraph;

/// "per 1 min": what every rate is given in.
pub(crate) fn rate_unit_label(unit: RateUnit) -> String {
    format!("per {}", unit.name())
}

pub(crate) fn direction_name(direction: NodeDirection) -> &'static str {
    match direction {
        NodeDirection::Up => "up",
        NodeDirection::Down => "down",
    }
}

fn rate_type_name(rate_type: RateType) -> &'static str {
    match rate_type {
        RateType::Auto => "auto",
        RateType::Manual => "manual",
    }
}

fn state_name(state: NodeState) -> &'static str {
    match state {
        NodeState::Clean => "clean",
        NodeState::MissingLink => "missing_link",
        NodeState::Warning => "warning",
        NodeState::Error => "error",
    }
}

pub(crate) fn kind_name(kind: &NodeViewKind) -> &'static str {
    match kind {
        NodeViewKind::Supplier(_) => "supplier",
        NodeViewKind::Consumer(_) => "consumer",
        NodeViewKind::Passthrough { .. } => "passthrough",
        NodeViewKind::Recipe(_) => "recipe",
        NodeViewKind::Spoil { .. } => "spoil",
        NodeViewKind::Plant { .. } => "plant",
    }
}

pub(crate) fn item_json(data: &DataCache, pair: ItemQualityPair) -> Value {
    json!({"item": data[pair.item].name(), "quality": data[pair.quality].name()})
}

fn modules_json(data: &DataCache, modules: &[ModuleQualityPair]) -> Value {
    modules
        .iter()
        .map(|pair| json!({"name": data[pair.module].name(), "quality": data[pair.quality].name()}))
        .collect()
}

fn labels(fixes: &[Fix]) -> Vec<&'static str> {
    fixes.iter().map(|fix| fix.label()).collect()
}

/// Adds the fields of `extra` to the object `value`.
fn extend(value: &mut Value, extra: Value) {
    if let (Value::Object(map), Value::Object(extra)) = (value, extra) {
        map.extend(extra);
    }
}

fn tabs_json(data: &DataCache, tabs: &[TabView], outputs: bool) -> Value {
    tabs.iter()
        .map(|tab| {
            let links: Vec<u32> = tab.links.iter().map(|link| link.0).collect();
            let mut value = item_json(data, tab.item);
            extend(&mut value, json!({"rate": tab.rate, "links": links}));
            if outputs {
                extend(
                    &mut value,
                    json!({"used_rate": tab.used_rate, "overproducing": tab.overproducing}),
                );
            }
            value
        })
        .collect()
}

fn recipe_json(data: &DataCache, recipe: &RecipeView, buildings: f64) -> Value {
    let beacon = recipe.beacon.as_ref().map(|beacon| {
        json!({
            "name": data[beacon.beacon.beacon].name(),
            "quality": data[beacon.beacon.quality].name(),
            "count": beacon.count,
            "per_assembler": beacon.per_assembler,
            "constant": beacon.constant,
            "modules": modules_json(data, &beacon.modules),
        })
    });
    json!({
        "recipe": data[recipe.recipe.recipe].name(),
        "recipe_quality": data[recipe.recipe.quality].name(),
        "low_priority": recipe.low_priority,
        "assembler": data[recipe.assembler.assembler].name(),
        "assembler_quality": data[recipe.assembler.quality].name(),
        "building_count": buildings,
        "modules": modules_json(data, &recipe.assembler_modules),
        "beacon": beacon,
        "fuel": recipe.fuel.map(|fuel| data[fuel].name()),
        "fuel_remains": recipe.fuel_remains.map(|item| data[item].name()),
        "speed_multiplier": recipe.speed_multiplier,
        "productivity_multiplier": recipe.productivity_multiplier,
        "consumption_multiplier": recipe.consumption_multiplier,
        "quality_multiplier": recipe.quality_multiplier,
        "assembler_speed": recipe.assembler_speed,
        "extra_productivity_percent": recipe.extra_productivity * 100.0,
        "energy_per_building_watts": recipe.assembler_energy_consumption,
    })
}

pub(crate) fn node_json(data: &DataCache, view: &NodeView) -> Value {
    let mut node = json!({
        "id": view.id.0,
        "kind": kind_name(&view.kind),
        "x": view.location.x,
        "y": view.location.y,
        "direction": direction_name(view.direction),
        "rate_type": rate_type_name(view.rate_type),
        "desired_rate": view.desired_rate,
        "actual_rate": view.actual_rate,
        "set_value": {
            "desired": view.desired_set_value,
            "actual": view.actual_set_value,
            "max": view.max_desired_set_value,
            "meaning": view.set_value_description,
        },
        "key_node": view.key_node,
        "key_node_title": view.key_node_title,
        "state": state_name(view.state),
        "inputs": tabs_json(data, &view.inputs, false),
        "outputs": tabs_json(data, &view.outputs, true),
        "errors": view.errors,
        "warnings": view.warnings,
        "error_fixes": labels(&view.error_fixes),
        "warning_fixes": labels(&view.warning_fixes),
    });
    match &view.kind {
        NodeViewKind::Supplier(item) | NodeViewKind::Consumer(item) | NodeViewKind::Passthrough { item, .. } => {
            extend(&mut node, item_json(data, *item));
        }
        NodeViewKind::Recipe(recipe) => extend(&mut node, recipe_json(data, recipe, view.actual_set_value)),
        NodeViewKind::Spoil { input, output } => {
            extend(&mut node, item_json(data, *input));
            extend(&mut node, json!({"spoil_result": data[output.item].name()}));
        }
        NodeViewKind::Plant { seed } => extend(&mut node, item_json(data, *seed)),
    }
    node
}

fn link_json(data: &DataCache, link: &LinkView) -> Value {
    let mut value = json!({
        "id": link.id.0,
        "from": link.supplier.0,
        "to": link.consumer.0,
        "rate": link.throughput,
        "valid": link.valid,
    });
    extend(&mut value, item_json(data, link.item));
    value
}

pub(crate) fn nodes_and_links(session: &Session) -> Value {
    let graph = session.graph();
    json!({"nodes": graph.nodes().count(), "links": graph.links().count()})
}

pub(crate) fn graph_json(open: &OpenGraph, round_assemblers: bool) -> Value {
    let session = open.document.session();
    let data = session.data();
    let nodes: Vec<Value> = session
        .node_views(round_assemblers)
        .iter()
        .map(|view| node_json(data, view))
        .collect();
    let links = session.link_views();
    let links: Vec<Value> = links.iter().map(|link| link_json(data, link)).collect();
    let solve_errors: Vec<Value> = session
        .solve_errors()
        .iter()
        .map(|error| {
            json!({
                "nodes": error.nodes.iter().map(|node| node.0).collect::<Vec<_>>(),
                "message": error.to_string(),
            })
        })
        .collect();
    json!({
        "preset": open.preset,
        "path": open.document.path().map(|path| path.display().to_string()),
        "rate_unit": rate_unit_label(session.graph().rate_unit),
        "nodes": nodes,
        "links": links,
        "solve_errors": solve_errors,
    })
}
