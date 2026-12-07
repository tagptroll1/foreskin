//! Which JSON can be read (`GraphSaveMigration.cs`). Versions 7 and 8 share their shape, so
//! there is nothing to convert.

use serde_json::Value;

use super::{GRAPH_OBJECT, MIN_READABLE_VERSION, SAVE_VERSION, VIEWER_OBJECT};

/// An object of the given kind with a readable integer version.
fn is_readable(value: &Value, object: &str) -> bool {
    let readable = |version: i64| (i64::from(MIN_READABLE_VERSION)..=i64::from(SAVE_VERSION)).contains(&version);
    value.get("Version").and_then(Value::as_i64).is_some_and(readable)
        && value.get("Object").and_then(Value::as_str) == Some(object)
}

pub(super) fn is_readable_graph(json: &str) -> bool {
    serde_json::from_str::<Value>(json).is_ok_and(|root| is_readable(&root, GRAPH_OBJECT))
}

pub(super) fn is_readable_viewer(json: &str) -> bool {
    serde_json::from_str::<Value>(json).is_ok_and(|root| {
        is_readable(&root, VIEWER_OBJECT)
            && root
                .get("ProductionGraph")
                .is_some_and(|graph| is_readable(graph, GRAPH_OBJECT))
    })
}
