//! The tools, one file per group; their schemas and descriptions are in `schema.rs`.

mod edit;
mod files;
mod perf;
mod recipe;
mod search;
mod view;

use crate::args::Args;
use crate::server::{Server, ToolResult};

pub(crate) fn call(server: &mut Server, name: &str, args: Args) -> Option<ToolResult> {
    Some(match name {
        "list_presets" => files::list_presets(server),
        "new_graph" => files::new_graph(server, args),
        "open_graph" => files::open_graph(server, args),
        "save_graph" => files::save_graph(server, args),
        "search_items" => search::search_items(server, args),
        "search_recipes" => search::search_recipes(server, args),
        "get_graph" => graph_payload(server),
        "add_node" => edit::add_node(server, args),
        "add_link" => edit::add_link(server, args),
        "delete_nodes" => edit::delete_nodes(server, args),
        "delete_link" => edit::delete_link(server, args),
        "auto_connect" => edit::auto_connect(server, args),
        "set_node" => edit::set_node(server, args),
        "set_recipe_node" => recipe::set_recipe_node(server, args),
        "apply_fix" => edit::apply_fix(server, args),
        "solve" => edit::solve(server),
        "perf_stats" => perf::perf_stats(server, args),
        "perf_benchmark" => perf::perf_benchmark(server, args),
        "perf_scale_graph" => perf::perf_scale_graph(server, args),
        _ => return None,
    })
}

/// The `get_graph` payload of the open graph.
pub(crate) fn graph_payload(server: &Server) -> ToolResult {
    let round = server.settings.round_assembler_count;
    server.graph().map(|open| view::graph_json(open, round))
}
