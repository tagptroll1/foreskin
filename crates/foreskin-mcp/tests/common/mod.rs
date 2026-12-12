//! An in-process MCP client: lines in, lines out, as over stdio.

use std::path::Path;

use foreskin_app::loading::DEFAULT_PRESET;
use foreskin_app::paths::list_presets;
use foreskin_app::settings::store::Settings;
use foreskin_mcp::Server;
use foreskin_mcp::protocol::handle_line;
use serde_json::{Value, json};

pub struct Client {
    server: Server,
    next_id: i64,
}

impl Client {
    /// A server on the bundled presets, with the Vanilla preset as the app's current one.
    pub fn start() -> Self {
        let bundled = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/presets");
        let user = tempfile::tempdir().unwrap();
        let settings = Settings {
            current_preset_name: DEFAULT_PRESET.into(),
            ..Settings::default()
        };
        Self {
            server: Server::new(list_presets(&bundled, user.path()), settings),
            next_id: 1,
        }
    }

    /// Sends a raw line; the reply line, if any.
    pub fn send(&mut self, line: &str) -> Option<String> {
        handle_line(&mut self.server, line)
    }

    pub fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        let message = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        let line = self.send(&message.to_string()).expect("a request gets a reply");
        let reply: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(reply["jsonrpc"], "2.0");
        assert_eq!(reply["id"], id);
        reply
    }

    /// The tool's payload, or the text of an `isError` result.
    pub fn call(&mut self, tool: &str, arguments: Value) -> Result<Value, String> {
        let reply = self.request("tools/call", json!({"name": tool, "arguments": arguments}));
        let result = &reply["result"];
        let text = result["content"][0]["text"].as_str().expect("a text result");
        if result["isError"] == true {
            return Err(text.to_string());
        }
        let parsed: Value = serde_json::from_str(text).unwrap();
        assert_eq!(parsed, result["structuredContent"]);
        Ok(parsed)
    }

    pub fn ok(&mut self, tool: &str, arguments: Value) -> Value {
        self.call(tool, arguments)
            .unwrap_or_else(|error| panic!("{tool} failed: {error}"))
    }

    pub fn error(&mut self, tool: &str, arguments: Value) -> String {
        match self.call(tool, arguments) {
            Ok(value) => panic!("{tool} should fail, gave {value}"),
            Err(text) => text,
        }
    }

    /// Adds a node; its id.
    pub fn add(&mut self, arguments: Value) -> i64 {
        self.ok("add_node", arguments)["node"]["id"].as_i64().unwrap()
    }
}

/// The node of that id in a `get_graph` payload.
pub fn node(graph: &Value, id: i64) -> &Value {
    let nodes = graph["nodes"].as_array().unwrap();
    let found = nodes.iter().find(|node| node["id"] == id);
    found.expect("the node is in the graph")
}

pub fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or_else(|| panic!("{value} is not a number"))
}
