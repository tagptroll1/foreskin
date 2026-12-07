//! Foreman graph files (`.fjson`) and the JSON the clipboard carries (`Serialization/*`).
//!
//! JSON text <-> documents here (`GraphSaveCodec`); documents <-> a live graph in
//! [`load_graph`] and [`build_graph`]. Files are read in save versions
//! [`MIN_READABLE_VERSION`] to [`SAVE_VERSION`] and written in the latter; version 7 needs no
//! conversion.

mod annotations;
mod copy;
mod document;
mod loader;
mod migration;
mod node_wire;
mod stj;
mod wire;
mod writer;

#[cfg(test)]
mod tests;

use serde::Serialize;
use serde::de::DeserializeOwned;

pub use annotations::{
    Annotation, ColorData, ShapeAnnotation, TextAnnotation, annotation_from_value, annotation_to_value,
    annotations_from_root, annotations_from_values, annotations_to_values,
};
pub use copy::NodeCopyOptions;
pub use document::{
    GraphDocument, KeyNodeClipboard, LinkDocument, ModuleRef, NodeCopyDocument, NodeData, NodeDocument, RecipeData,
    SolverSettings, ViewerDocument, ViewerUi,
};
pub use loader::{Batch, LoadError, apply_viewer_settings, load_graph};
pub use writer::{ViewState, build_graph, build_viewer};

/// The version written.
pub const SAVE_VERSION: i32 = 8;
/// The oldest version that can still be read.
pub const MIN_READABLE_VERSION: i32 = 7;

const VIEWER_OBJECT: &str = "ProductionGraphViewer";
const GRAPH_OBJECT: &str = "ProductionGraph";
const NODE_COPY_OBJECT: &str = "NodeCopyOptions";

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    /// Not JSON, not the expected kind of object, or of a version that cannot be read.
    #[error(
        "This save file is too old or corrupt. Try opening it in the previous Foreman release and saving it again, then open the new file here."
    )]
    Unsupported,
    #[error("the save file could not be read: {0}")]
    Json(#[from] serde_json::Error),
}

/// C# `File.ReadAllText` drops a byte order mark.
fn without_bom(json: &str) -> &str {
    json.strip_prefix('\u{feff}').unwrap_or(json)
}

fn parse<T: DeserializeOwned>(json: &str) -> Result<T, serde_json::Error> {
    serde_json::from_str(without_bom(json))
}

fn emit(value: &impl Serialize, indented: bool) -> String {
    stj::to_string(value, indented)
}

/// Reads a graph fragment.
pub fn read_graph(json: &str) -> Result<GraphDocument, SaveError> {
    if !migration::is_readable_graph(without_bom(json)) {
        return Err(SaveError::Unsupported);
    }
    Ok(parse::<wire::GraphWire>(json)?.into())
}

/// Reads a graph file.
pub fn read_viewer(json: &str) -> Result<ViewerDocument, SaveError> {
    if !migration::is_readable_viewer(without_bom(json)) {
        return Err(SaveError::Unsupported);
    }
    parse::<wire::ViewerWire>(json)?
        .into_document()
        .ok_or(SaveError::Unsupported)
}

/// Reads the graph of a graph fragment or of a whole graph file.
pub fn read_graph_payload(json: &str) -> Result<GraphDocument, SaveError> {
    match read_graph(json) {
        Err(SaveError::Unsupported) => read_viewer(json).map(|viewer| viewer.graph),
        result => result,
    }
}

pub fn read_node_copy_options(json: &str) -> Option<NodeCopyDocument> {
    parse::<wire::NodeCopyWire>(json).ok()?.into_document()
}

pub fn read_key_node_clipboard(json: &str) -> Option<KeyNodeClipboard> {
    parse::<wire::KeyNodeWire>(json).ok()?.into_document()
}

pub fn write_graph(document: &GraphDocument, indented: bool) -> String {
    emit(&wire::GraphWire::from(document), indented)
}

/// Graph files are written indented.
pub fn write_viewer(document: &ViewerDocument, indented: bool) -> String {
    emit(&wire::ViewerWire::from(document), indented)
}

pub fn write_node_copy_options(document: &NodeCopyDocument, indented: bool) -> String {
    emit(&wire::NodeCopyWire::from(document), indented)
}

pub fn write_key_node_clipboard(document: &KeyNodeClipboard, indented: bool) -> String {
    emit(&wire::KeyNodeWire::from(document), indented)
}
