//! Performance probes for work on the app's speed: `perf_stats` (process CPU, memory and the
//! timing of every tool call), `perf_benchmark` (times the operations the app repeats) and
//! `perf_scale_graph` (makes a graph bigger to stress them).

use std::time::Instant;

use foreskin_app::settings::store::grid_unit;
use foreskin_data::load::{LoadOptions, load_preset};
use foreskin_graph::nodes::Point;
use foreskin_graph::save::{read_graph_payload, read_viewer, write_viewer};
use foreskin_graph::session::Grid;
use serde_json::{Value, json};

use super::view;
use crate::args::Args;
use crate::perf::{measure, ms};
use crate::server::{Server, ToolResult};

const OPERATIONS: &str = "solve, node_views, link_views, serialize, parse, dirty_check or load_preset";
/// Space between copies made by `perf_scale_graph`.
const COPY_GAP: i32 = 400;

pub(super) fn perf_stats(server: &mut Server, args: Args) -> ToolResult {
    let mut stats = server.stats.to_json();
    stats["graph"] = match &server.graph {
        Some(open) => {
            let mut size = view::nodes_and_links(open.document.session());
            size["preset"] = json!(open.preset);
            size
        }
        None => Value::Null,
    };
    if args.bool("reset")?.unwrap_or(false) {
        server.stats.reset_calls();
    }
    Ok(stats)
}

pub(super) fn perf_benchmark(server: &mut Server, args: Args) -> ToolResult {
    let operation = args.required_str("operation")?;
    let iterations = args.count("iterations", 10, 1000)?;
    if operation == "load_preset" {
        let open_preset = server.graph.as_ref().map(|open| open.preset.clone());
        let (preset, _) = server.find_preset(args.str("preset")?.or(open_preset.as_deref()))?;
        // As the app loads it: with icons.
        let options = LoadOptions {
            load_icons: true,
            filter_recipes: server.settings.use_recipe_bw_filters,
        };
        let mut result = measure(iterations, || {
            load_preset(&preset, options, |_, _| {}).map_err(|error| error.to_string())
        })?;
        result["operation"] = json!(operation);
        result["preset"] = json!(preset.name);
        return Ok(result);
    }
    let round = server.settings.round_assembler_count;
    let document = &mut server.graph_mut()?.document;
    let mut result = match operation {
        // Everything marked changed, as after loading a graph or changing a setting.
        "solve" => measure(iterations, || {
            document.session_mut().update(|_, _| ());
            Ok(())
        }),
        // The canvas builds these every frame.
        "node_views" => measure(iterations, || Ok(document.session().node_views(round))),
        "link_views" => measure(iterations, || Ok(document.session().link_views())),
        "serialize" => measure(iterations, || Ok(write_viewer(&document.viewer_document(), true))),
        "parse" => {
            let json = write_viewer(&document.viewer_document(), true);
            measure(iterations, || read_viewer(&json).map_err(|error| error.to_string()))
        }
        // The app serializes the graph after every edit to tell whether it is unsaved.
        "dirty_check" => measure(iterations, || {
            document.refresh_dirty();
            Ok(())
        }),
        other => return Err(format!("Unknown operation '{other}'. Use {OPERATIONS}.")),
    }?;
    result["operation"] = json!(operation);
    result["graph"] = view::nodes_and_links(document.session());
    Ok(result)
}

pub(super) fn perf_scale_graph(server: &mut Server, args: Args) -> ToolResult {
    let copies = args.count("copies", 1, 100)?;
    let grid = Grid {
        unit: grid_unit(server.settings.minor_gridlines),
        show: server.settings.alt_gridlines,
    };
    let start = Instant::now();
    let open = server.graph_mut()?;
    let json = write_viewer(&open.document.viewer_document(), false);
    let payload = read_graph_payload(&json).map_err(|error| error.to_string())?;
    let session = open.document.session_mut();
    let locations: Vec<Point> = session.graph().nodes().map(|node| node.location).collect();
    let Some(top) = locations.iter().map(|location| location.y).min() else {
        return Err("The graph has no nodes to copy".into());
    };
    let bottom = locations.iter().map(|location| location.y).max().unwrap_or(top);
    let count = locations.len() as i64;
    let sum_x: i64 = locations.iter().map(|location| i64::from(location.x)).sum();
    let sum_y: i64 = locations.iter().map(|location| i64::from(location.y)).sum();
    // Copies are centred like an import: at the average node location.
    let (x, y) = ((sum_x / count) as i32, (sum_y / count) as i32);
    let step = bottom - top + COPY_GAP;
    for copy in 1..=copies {
        let origin = Point::new(x, y + step * copy as i32);
        session
            .import(&payload, origin, grid, false)
            .map_err(|error| error.to_string())?;
    }
    let size = view::nodes_and_links(session);
    // Importing may add objects to the data.
    open.pristine = false;
    Ok(json!({"copies": copies, "graph": size, "elapsed_ms": ms(start.elapsed())}))
}
