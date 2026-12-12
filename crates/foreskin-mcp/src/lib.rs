//! Foreskin's MCP server: lets an LLM client load a preset, search items and recipes, build,
//! edit and solve a node graph and save it as a `.fjson` the app opens. It speaks MCP over
//! stdio (newline-delimited JSON-RPC 2.0); [`protocol::handle_line`] is the whole transport,
//! so tests drive it in-process. There is no link to a running app.

mod args;
mod lookup;
mod perf;
pub mod protocol;
mod schema;
mod server;
mod tools;

pub use server::Server;
