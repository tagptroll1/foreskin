//! The lines of `sprites.jsonl`.

use serde::Deserialize;
use serde_json::{Map, Value};

/// The sprite definition tables of one entity prototype, as exported.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Definition {
    pub name: String,
    /// The prototype type.
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, deserialize_with = "table")]
    pub graphics: Map<String, Value>,
}

/// An empty Lua table is written as a list or an object.
fn table<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Map<String, Value>, D::Error> {
    Ok(match Value::deserialize(deserializer)? {
        Value::Object(map) => map,
        _ => Map::new(),
    })
}

/// A line that cannot be read costs only its own entity.
pub fn parse_definitions(text: &str) -> Vec<Definition> {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .filter_map(|line| match serde_json::from_str(line) {
            Ok(definition) => Some(definition),
            Err(error) => {
                log::warn!("Ignoring a line of the sprite export: {error}");
                None
            }
        })
        .collect()
}
