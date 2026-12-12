//! Node and link editing: `add_node`, `add_link`, `delete_nodes`, `delete_link`,
//! `auto_connect`, `set_node`, `apply_fix` and `solve`.

use foreskin_data::model::DataCache;
use foreskin_graph::links::LinkType;
use foreskin_graph::nodes::{NodeDirection, NodeId, Point, RateType};
use foreskin_graph::quality::RecipeQualityPair;
use foreskin_graph::session::{Connect, NewNode, Session, SessionEvent};
use serde_json::json;

use super::{graph_payload, view};
use crate::args::{Args, missing};
use crate::lookup;
use crate::server::{Server, ToolResult};

/// Vertical distance between a new node and the node it is connected to.
const ROW_HEIGHT: i32 = 200;
/// Horizontal distance from the right-most node of a row that is taken.
const COLUMN_WIDTH: i32 = 300;
const KINDS: &str = "supplier, consumer, passthrough, recipe, spoil or plant";

fn new_node(data: &DataCache, kind: &str, args: Args) -> Result<NewNode, String> {
    let quality = lookup::quality(data, args.str("quality")?)?;
    Ok(match kind {
        "supplier" => NewNode::Supplier(lookup::item_pair(data, args, "item")?),
        "consumer" => NewNode::Consumer(lookup::item_pair(data, args, "item")?),
        "passthrough" => NewNode::Passthrough(lookup::item_pair(data, args, "item")?),
        "recipe" => {
            let recipe = lookup::recipe(data, args.required_str("recipe")?)?;
            NewNode::Recipe(RecipeQualityPair::new(recipe, quality))
        }
        "spoil" => {
            let input = lookup::item_pair(data, args, "item")?;
            let name = lookup::item_name(data, input.item);
            let output = data[input.item]
                .spoil_result
                .ok_or_else(|| format!("'{name}' does not spoil"))?;
            NewNode::Spoil { input, output }
        }
        "plant" => {
            let seed = lookup::item(data, args.required_str("item")?)?;
            let name = lookup::item_name(data, seed);
            let process = data[seed]
                .plant_result
                .ok_or_else(|| format!("'{name}' cannot be planted"))?;
            NewNode::Plant { process, quality }
        }
        other => return Err(format!("Unknown kind '{other}'. Use {KINDS}.")),
    })
}

/// Where a node goes without `x` / `y`: one row below the node whose input it supplies or
/// above the node whose output it takes (mirrored for "down" nodes), else on row y = 0; at
/// the connected node's x (0 without one), or right of the right-most node of a taken row.
fn placement(session: &Session, connect: Connect) -> Point {
    let graph = session.graph();
    let (start, y) = match connect {
        Connect::Disconnected => (0, 0),
        Connect::Supplier(origin) | Connect::Consumer(origin) => {
            let node = &graph[origin];
            let below = matches!(connect, Connect::Supplier(_)) == (node.direction == NodeDirection::Up);
            let step = if below { ROW_HEIGHT } else { -ROW_HEIGHT };
            (node.location.x, node.location.y + step)
        }
    };
    let right_most = graph
        .nodes()
        .filter(|node| (node.location.y - y).abs() < ROW_HEIGHT / 2)
        .map(|node| node.location.x)
        .max();
    Point::new(right_most.map_or(start, |x| x + COLUMN_WIDTH), y)
}

pub(crate) fn node_payload(server: &Server, id: NodeId) -> ToolResult {
    let open = server.graph()?;
    let round = server.settings.round_assembler_count;
    let session = open.document.session();
    let Some(view) = session.node_view(id, round) else {
        return Err(format!("Node {} is gone", id.0));
    };
    Ok(json!({
        "rate_unit": view::rate_unit_label(session.graph().rate_unit),
        "node": view::node_json(session.data(), &view),
    }))
}

pub(super) fn add_node(server: &mut Server, args: Args) -> ToolResult {
    let session = server.graph()?.document.session();
    let data = session.data();
    let new = new_node(data, args.required_str("kind")?, args)?;
    let (connect, item, direction) = match args.object("connect")? {
        None => (Connect::Disconnected, None, session.graph().default_node_direction),
        Some(connect) => {
            let origin = lookup::node(session, connect.required_i64("node")?)?;
            let item = lookup::item_pair(data, connect, "item")?;
            let node = &session.graph()[origin];
            let side_name = connect.required_str("side")?;
            let (side, items) = match side_name {
                "input" => (Connect::Supplier(origin), node.inputs()),
                "output" => (Connect::Consumer(origin), node.outputs()),
                other => return Err(format!("Unknown side '{other}'. Use input or output.")),
            };
            if !items.contains(&item) {
                let name = lookup::item_name(data, item.item);
                return Err(format!("Node {} has no {name} on its {side_name} side", origin.0));
            }
            (side, Some(item), node.direction)
        }
    };
    let auto = placement(session, connect);
    let location = Point::new(args.i32("x")?.unwrap_or(auto.x), args.i32("y")?.unwrap_or(auto.y));

    let session = server.graph_mut()?.document.session_mut();
    session.take_events();
    let result = session.add_node(new, item, connect, location, direction);
    let added = session.take_events().into_iter().find_map(|event| match event {
        SessionEvent::NodeAdded(id) => Some(id),
        _ => None,
    });
    let id = match (result, added) {
        (Ok(id), _) => id,
        (Err(error), added) => {
            // A node that could not be linked as asked is taken back out.
            if let Some(added) = added {
                session.delete_node(added);
            }
            return Err(format!("Could not add the node: {error}"));
        }
    };
    // A new node has no other link than the one just made.
    let node = &session.graph()[id];
    let links = [node.input_links(), node.output_links()].concat();
    let link = links.first().map(|link| link.0);
    let mut payload = node_payload(server, id)?;
    payload["link_id"] = json!(link);
    Ok(payload)
}

pub(super) fn add_link(server: &mut Server, args: Args) -> ToolResult {
    let open = server.graph_mut()?;
    let session = open.document.session();
    let from = lookup::node(session, args.required_i64("from")?)?;
    let to = lookup::node(session, args.required_i64("to")?)?;
    let item = lookup::item_pair(session.data(), args, "item")?;
    let id = open
        .document
        .session_mut()
        .create_link(from, to, item)
        .map_err(|error| format!("Could not link node {} to node {}: {error}", from.0, to.0))?;
    Ok(json!({"link_id": id.0}))
}

fn node_ids(session: &Session, args: Args) -> Result<Vec<NodeId>, String> {
    let ids = args.i64_list("ids")?.ok_or_else(|| missing("ids"))?;
    ids.into_iter().map(|id| lookup::node(session, id)).collect()
}

pub(super) fn delete_nodes(server: &mut Server, args: Args) -> ToolResult {
    let open = server.graph_mut()?;
    let ids = node_ids(open.document.session(), args)?;
    open.document.session_mut().delete_nodes(&ids);
    Ok(json!({"deleted": ids.iter().map(|id| id.0).collect::<Vec<_>>()}))
}

pub(super) fn delete_link(server: &mut Server, args: Args) -> ToolResult {
    let open = server.graph_mut()?;
    let id = lookup::link(open.document.session(), args.required_i64("id")?)?;
    open.document.session_mut().delete_link(id);
    Ok(json!({"deleted": id.0}))
}

pub(super) fn auto_connect(server: &mut Server, args: Args) -> ToolResult {
    let open = server.graph_mut()?;
    let made = if args.has("ids") {
        let ids = node_ids(open.document.session(), args)?;
        let side = match args.str("side")?.unwrap_or("input") {
            "input" => LinkType::Input,
            "output" => LinkType::Output,
            other => return Err(format!("Unknown side '{other}'. Use input or output.")),
        };
        open.document.session_mut().autoconnect_selected(&ids, side)
    } else {
        open.document.session_mut().autoconnect()
    };
    Ok(json!({"links_made": made}))
}

fn parse_direction(name: &str) -> Result<NodeDirection, String> {
    match name {
        "up" => Ok(NodeDirection::Up),
        "down" => Ok(NodeDirection::Down),
        other => Err(format!("Unknown direction '{other}'. Use up or down.")),
    }
}

fn parse_rate_type(name: &str) -> Result<RateType, String> {
    match name {
        "auto" => Ok(RateType::Auto),
        "manual" => Ok(RateType::Manual),
        other => Err(format!("Unknown rate_type '{other}'. Use auto or manual.")),
    }
}

pub(super) fn set_node(server: &mut Server, args: Args) -> ToolResult {
    let open = server.graph_mut()?;
    let session = open.document.session();
    let (graph, data) = (session.graph(), session.data());
    let id = lookup::node(session, args.required_i64("id")?)?;
    let rate = args.f64("rate")?;
    // A rate is a value set by hand, so it makes the node manual unless told otherwise.
    let rate_type = args.str("rate_type")?.map(parse_rate_type).transpose()?;
    let rate_type = rate_type.or(rate.map(|_| RateType::Manual));
    let max = graph.max_desired_set_value(id);
    if let Some(rate) = rate.filter(|rate| !(0.0..=max).contains(rate)) {
        return Err(format!("'rate' {rate} is out of range: 0 to {max}"));
    }
    let direction = args.str("direction")?.map(parse_direction).transpose()?;
    let low_priority = args.bool("low_priority")?;
    if low_priority.is_some() {
        lookup::recipe_node(session, id)?;
    }
    let (key_node, title) = (args.bool("key_node")?, args.str("key_node_title")?);
    let location = graph[id].location;
    let x = args.i32("x")?.unwrap_or(location.x);
    let y = args.i32("y")?.unwrap_or(location.y);
    // As the editors: switching to manual keeps the current value.
    let switch = rate_type.filter(|&rate_type| rate_type != graph[id].rate_type());
    let current = graph.actual_set_value(data, id).clamp(0.0, max);
    let value = rate.unwrap_or(current);

    let session = open.document.session_mut();
    if let Some(rate_type) = switch {
        session.set_rate_type(id, rate_type);
    }
    if switch.is_some() || rate.is_some() {
        session.set_desired_set_value(id, value);
    }
    if let Some(low_priority) = low_priority {
        session
            .set_low_priority(id, low_priority)
            .map_err(|error| error.to_string())?;
    }
    if let Some(direction) = direction {
        session.set_direction(id, direction);
    }
    if let Some(key_node) = key_node {
        session.set_key_node(id, key_node);
    }
    if let Some(title) = title {
        session.set_key_node_title(id, title);
    }
    session.set_location(id, Point::new(x, y));
    node_payload(server, id)
}

pub(super) fn apply_fix(server: &mut Server, args: Args) -> ToolResult {
    let open = server.graph_mut()?;
    let session = open.document.session();
    let id = lookup::node(session, args.required_i64("id")?)?;
    let name = args.required_str("fix")?;
    let mut offered = session.error_fixes(id);
    offered.extend(session.warning_fixes(id));
    let Some(&fix) = offered.iter().find(|fix| fix.label().eq_ignore_ascii_case(name)) else {
        let labels: Vec<&str> = offered.iter().map(|fix| fix.label()).collect();
        let labels = lookup::list(&labels);
        return Err(format!("Fix '{name}' is not offered. Offered: {labels}"));
    };
    open.document
        .session_mut()
        .apply_fix(id, fix)
        .map_err(|error| error.to_string())?;
    if open.document.session().graph().node(id).is_none() {
        return Ok(json!({"deleted": id.0}));
    }
    node_payload(server, id)
}

/// Solves the whole graph again, not only what changed, and returns the `get_graph` payload.
pub(super) fn solve(server: &mut Server) -> ToolResult {
    server.graph_mut()?.document.session_mut().update(|_, _| ());
    graph_payload(server)
}
