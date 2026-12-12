//! MCP over newline-delimited JSON-RPC 2.0: one message per line in, at most one line out.
//! Tool failures are tool results with `isError`, so the client sees them as the model's
//! problem to fix, not as a broken server.

use serde_json::{Map, Value, json};

use crate::schema;
use crate::server::Server;

pub const PROTOCOL_VERSION: &str = "2025-06-18";

pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;

/// Shown to the client after `initialize`, as guidance for the model.
const INSTRUCTIONS: &str = "Builds Foreskin (Factorio production planner) node graphs. Typical flow: \
new_graph -> search_items / search_recipes -> add_node a consumer of the wanted item with a manual rate -> \
add_node recipe nodes connected to the inputs upstream -> add_node suppliers for raw inputs -> solve -> \
save_graph. Open the saved .fjson in the Foreskin app.";

/// Handles one line from the client; the reply line, if any (notifications get none).
pub fn handle_line(server: &mut Server, line: &str) -> Option<String> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let message: Value = match serde_json::from_str(line) {
        Ok(message) => message,
        Err(error) => return Some(error_reply(&Value::Null, PARSE_ERROR, &format!("Parse error: {error}"))),
    };
    handle_message(server, &message).map(|reply| reply.to_string())
}

fn handle_message(server: &mut Server, message: &Value) -> Option<Value> {
    let Some(object) = message.as_object() else {
        // Batches were dropped from MCP in 2025-06-18.
        return Some(json_error(
            &Value::Null,
            INVALID_REQUEST,
            "Invalid Request: not an object",
        ));
    };
    let id = object.get("id");
    let Some(method) = object.get("method").and_then(Value::as_str) else {
        // A response from the client (we send no requests) needs no reply.
        if object.contains_key("result") || object.contains_key("error") {
            return None;
        }
        let message = "Invalid Request: no method";
        return id.map(|id| json_error(id, INVALID_REQUEST, message));
    };
    let empty = Map::new();
    let params = object.get("params").and_then(Value::as_object).unwrap_or(&empty);
    let outcome = dispatch(server, method, params);
    // Notifications never get a reply, not even an error.
    let id = id?;
    Some(match outcome {
        Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
        Err((code, text)) => json_error(id, code, &text),
    })
}

fn dispatch(server: &mut Server, method: &str, params: &Map<String, Value>) -> Result<Value, (i64, String)> {
    match method {
        "initialize" => Ok(json!({
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "foreskin", "version": env!("CARGO_PKG_VERSION")},
            "instructions": INSTRUCTIONS,
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": schema::tools()})),
        "tools/call" => call_tool(server, params),
        method if method.starts_with("notifications/") => Ok(Value::Null),
        _ => Err((METHOD_NOT_FOUND, format!("Method not found: {method}"))),
    }
}

fn call_tool(server: &mut Server, params: &Map<String, Value>) -> Result<Value, (i64, String)> {
    let Some(name) = params.get("name").and_then(Value::as_str) else {
        return Err((INVALID_PARAMS, "tools/call needs a tool name".into()));
    };
    let empty = Map::new();
    let arguments = match params.get("arguments") {
        None | Some(Value::Null) => &empty,
        Some(Value::Object(arguments)) => arguments,
        Some(_) => return Err((INVALID_PARAMS, "tool arguments must be an object".into())),
    };
    match server.call_tool(name, arguments) {
        Some(Ok(value)) => {
            let text = serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string());
            Ok(json!({
                "content": [{"type": "text", "text": text}],
                "structuredContent": value,
                "isError": false,
            }))
        }
        Some(Err(text)) => Ok(json!({
            "content": [{"type": "text", "text": text}],
            "isError": true,
        })),
        None => Err((INVALID_PARAMS, format!("Unknown tool: {name}"))),
    }
}

fn json_error(id: &Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

fn error_reply(id: &Value, code: i64, message: &str) -> String {
    json_error(id, code, message).to_string()
}
