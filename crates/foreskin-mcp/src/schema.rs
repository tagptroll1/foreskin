//! `tools/list`: names, descriptions and JSON Schemas of the tools. The descriptions are all
//! the documentation a model gets, so they name units, defaults and the typical flow.

use serde_json::{Value, json};

fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        },
    })
}

fn string(description: &str) -> Value {
    json!({"type": "string", "description": description})
}

fn integer(description: &str) -> Value {
    json!({"type": "integer", "description": description})
}

fn number(description: &str) -> Value {
    json!({"type": "number", "description": description})
}

fn boolean(description: &str) -> Value {
    json!({"type": "boolean", "description": description})
}

fn quality() -> Value {
    string("Internal quality name (e.g. normal, rare); default: the preset's default quality")
}

fn modules(description: &str) -> Value {
    json!({
        "type": "array",
        "description": description,
        "items": {
            "type": "object",
            "properties": {"name": string("Internal module name"), "quality": quality()},
            "required": ["name"],
            "additionalProperties": false,
        },
    })
}

const FLOW: &str = "Typical flow: new_graph -> search_items / search_recipes -> add_node a consumer of the \
wanted item, then set_node it to a manual rate -> add_node recipe nodes connected to the inputs going \
upstream -> add_node suppliers for raw inputs -> solve -> save_graph.";

pub(crate) fn tools() -> Vec<Value> {
    vec![
        tool(
            "list_presets",
            "Lists the Factorio data presets (bundled and user exported) and which one is the Foreskin \
             app's current preset (used by new_graph and open_graph when no preset is given).",
            json!({}),
            &[],
        ),
        tool(
            "new_graph",
            &format!(
                "Starts a new empty node graph on a preset, with the app's defaults for a new graph \
                 (rate unit, assembler and module choice, node direction). Replaces the open graph: \
                 unsaved changes to it are dropped. Loading a preset takes a few seconds; the same \
                 preset again is fast. {FLOW}"
            ),
            json!({"preset": string("Preset name from list_presets; default: the app's current preset")}),
            &[],
        ),
        tool(
            "open_graph",
            "Opens a Foreskin graph file (.fjson, also Foreman 2 saves) like the app does, replacing the \
             open graph (unsaved changes are dropped). Returns warnings when the preset does not match \
             the mods, items or recipes of the file.",
            json!({
                "path": string("Path of the .fjson file; relative paths are from the server's working directory"),
                "preset": string("Preset to open it on; default: the app's current preset"),
            }),
            &["path"],
        ),
        tool(
            "save_graph",
            "Saves the open graph as a .fjson file (format v8) the Foreskin app opens; '.fjson' is added \
             if missing and an existing file is overwritten. Returns the absolute path.",
            json!({"path": string("Where to save; required unless the graph was opened or saved before")}),
            &[],
        ),
        tool(
            "search_items",
            "Finds items and fluids of the open graph's preset by case-insensitive substring of their \
             internal or display name; exact and prefix matches of the internal name come first. Use the \
             internal 'name' in other tools.",
            json!({
                "query": string("Text to look for, e.g. 'gear' or 'iron plate'"),
                "limit": integer("Most results to return, 1 to 500; default 25"),
                "include_hidden": boolean("Also list disabled or unavailable items; default false"),
            }),
            &["query"],
        ),
        tool(
            "search_recipes",
            "Finds recipes of the open graph's preset by name (case-insensitive substring of internal or \
             display name) and/or by an exact product or ingredient. Returns ingredients and products \
             with amounts per craft, the craft time in seconds and the crafting machines.",
            json!({
                "query": string("Text to look for in recipe names; default: any"),
                "product": string("Internal item name the recipe must make"),
                "ingredient": string("Internal item name the recipe must use"),
                "limit": integer("Most results to return, 1 to 500; default 25"),
                "include_hidden": boolean("Also list disabled or unavailable recipes; default false"),
            }),
            &[],
        ),
        tool(
            "get_graph",
            "Returns the open graph: every node (id, kind, item or recipe, x/y, direction, rate type, \
             desired and actual rate, set value, key node, input and output item rates with their link \
             ids, errors and warnings with the labels of their fixes; recipe nodes also assembler, \
             building count, modules, beacon, fuel, speed and productivity), every link (id, from node, \
             to node, item, rate) and solve errors. Rates are per the graph's 'rate_unit'.",
            json!({}),
            &[],
        ),
        tool(
            "add_node",
            "Adds a node and returns it (with its input and output items) and, when connected, the new \
             link id. Kinds: supplier (makes an item from nothing: raw resources), consumer (takes an \
             item out: the goal), passthrough (passes an item through), recipe (a recipe in buildings), \
             spoil (an item spoiling into its spoil result), plant (a seed growing on farm tiles). \
             Recipe nodes get the default assembler and modules like in the app. With 'connect' the \
             node is linked to an existing node: side 'input' makes the new node supply that node's \
             input item, side 'output' makes it take that node's output item. Without x/y the node goes \
             one row (200) below the node whose input it supplies, or above the node whose output it \
             takes (mirrored for 'down' nodes), else on row y=0; at that node's x (0 without one), or \
             300 right of the right-most node already on that row.",
            json!({
                "kind": {
                    "type": "string",
                    "enum": ["supplier", "consumer", "passthrough", "recipe", "spoil", "plant"],
                    "description": "Node kind",
                },
                "item": string("Internal item name: for supplier, consumer, passthrough, spoil (the item that \
                    spoils) and plant (the seed)"),
                "recipe": string("Internal recipe name, for kind recipe"),
                "quality": quality(),
                "x": integer("Canvas x; default: see the placement rule"),
                "y": integer("Canvas y (down is positive); default: see the placement rule"),
                "connect": {
                    "type": "object",
                    "description": "Link the new node to an existing one",
                    "properties": {
                        "node": integer("Id of the existing node"),
                        "side": {
                            "type": "string",
                            "enum": ["input", "output"],
                            "description": "Side of the existing node to link to",
                        },
                        "item": string("Internal name of the item linked"),
                        "quality": quality(),
                    },
                    "required": ["node", "side", "item"],
                    "additionalProperties": false,
                },
            }),
            &["kind"],
        ),
        tool(
            "add_link",
            "Links an output item of one node to the same input item of another.",
            json!({
                "from": integer("Id of the node that supplies the item"),
                "to": integer("Id of the node that consumes the item"),
                "item": string("Internal item name"),
                "quality": quality(),
            }),
            &["from", "to", "item"],
        ),
        tool(
            "delete_nodes",
            "Deletes nodes and their links.",
            json!({"ids": {"type": "array", "items": {"type": "integer"}, "description": "Node ids"}}),
            &["ids"],
        ),
        tool(
            "delete_link",
            "Deletes a link.",
            json!({"id": integer("Link id")}),
            &["id"],
        ),
        tool(
            "auto_connect",
            "Links unlinked items to the nearest node that has the item on the other side, like the app's \
             Autoconnect. Without ids: every unlinked input of the graph. With ids: only among those \
             nodes, on the given side. Returns how many links were made.",
            json!({
                "ids": {"type": "array", "items": {"type": "integer"}, "description": "Node ids; default: all"},
                "side": {
                    "type": "string",
                    "enum": ["input", "output"],
                    "description": "With ids: link unlinked inputs or outputs; default input",
                },
            }),
            &[],
        ),
        tool(
            "set_node",
            "Changes a node; only the given fields. 'rate' is the value set by hand: an item rate in the \
             graph's rate unit for supplier, consumer and passthrough nodes, the number of buildings for \
             recipe nodes, inventory slots for spoil nodes and farm tiles for plant nodes. Giving a rate \
             makes the node manual unless rate_type says otherwise; auto nodes take what the solver \
             finds. Returns the node.",
            json!({
                "id": integer("Node id"),
                "rate_type": {"type": "string", "enum": ["auto", "manual"], "description": "Solver chooses, or fixed"},
                "rate": number("Value set by hand, see above; at least 0"),
                "low_priority": boolean("Recipe nodes: used only when other recipes cannot cover the need"),
                "direction": {"type": "string", "enum": ["up", "down"], "description": "Flow direction"},
                "key_node": boolean("Show the node in the key node summary"),
                "key_node_title": string("Title in the key node summary"),
                "x": integer("Canvas x"),
                "y": integer("Canvas y (down is positive)"),
            }),
            &["id"],
        ),
        tool(
            "set_recipe_node",
            "Changes the buildings of a recipe node like the app's recipe editor; only the given fields, \
             applied in this order: assembler, fuel, modules, beacon, beacon counts, beacon modules, extra \
             productivity. A choice the editor would not offer is an error naming the allowed values. \
             Returns the node with its new speed and productivity.",
            json!({
                "id": integer("Recipe node id"),
                "assembler": string("Internal name of the building (assembler, furnace, miner, ...)"),
                "assembler_quality": quality(),
                "fuel": string("Internal item name of the fuel, for burner buildings"),
                "modules": modules("Building modules, replacing the current ones; [] removes them"),
                "beacon": {
                    "type": ["string", "null"],
                    "description": "Internal beacon name, or null to remove the beacon",
                },
                "beacon_quality": quality(),
                "beacon_count": number("Beacons reaching each building (their effect counts), 0 to 1000"),
                "beacons_per_assembler": number("Beacons built per building (power, totals), 0 to 1000"),
                "beacons_constant": number("Extra beacons built in total (power, totals), 0 to 1000"),
                "beacon_modules": modules("Modules of each beacon, replacing the current ones"),
                "extra_productivity": number("Extra productivity bonus in percent (research), 0 to 100000"),
            }),
            &["id"],
        ),
        tool(
            "apply_fix",
            "Applies one of the fixes a node offers for its errors or warnings (see error_fixes and \
             warning_fixes in get_graph), by its label.",
            json!({
                "id": integer("Node id"),
                "fix": string("Fix label, e.g. 'Auto-select assembler & quality'"),
            }),
            &["id", "fix"],
        ),
        tool(
            "solve",
            "Solves the whole graph again and returns the get_graph payload. Edits already solve what \
             they change; call this to read the results.",
            json!({}),
            &[],
        ),
        tool(
            "perf_stats",
            "Performance numbers of this server process: CPU seconds (user, system, average load), \
             resident and peak memory in MiB, thread count, the last preset load time and, per tool, \
             call count and total / mean / max / last time in ms. Linux only for CPU and memory.",
            json!({"reset": boolean("Clear the per-tool timings after reading them; default false")}),
            &[],
        ),
        tool(
            "perf_benchmark",
            "Times an operation the app repeats, on the open graph, in this process: solve (full solve), \
             node_views and link_views (built for every frame drawn), serialize (graph to .fjson text, \
             done for saving and after every edit), parse (.fjson text to a graph), dirty_check (the \
             unsaved-changes check after every edit) or load_preset (with icons, as the app; slow, \
             needs no graph). Returns wall time min / median / mean / max / total in ms, the CPU ms \
             used and the CPU load (above 1 is more than one busy core).",
            json!({
                "operation": {
                    "type": "string",
                    "enum": ["solve", "node_views", "link_views", "serialize", "parse", "dirty_check", "load_preset"],
                    "description": "What to time",
                },
                "iterations": integer("Runs, 1 to 1000; default 10"),
                "preset": string("load_preset only: preset name; default: the open graph's or the app's current"),
            }),
            &["operation"],
        ),
        tool(
            "perf_scale_graph",
            "Stress testing: adds copies of all nodes and links of the open graph below it, to measure \
             how the app's operations scale with graph size. Changes the graph.",
            json!({"copies": integer("Copies to add, 1 to 100; default 1")}),
            &[],
        ),
    ]
}
