//! Copy, cut, paste and graph import (the clipboard parts of `ProductionGraphViewer`,
//! `AnnotationClipboardCodec.cs`, the key node status entries of `BaseNodeElement`). The JSON
//! is Foreman's, so copying works between the two.

use std::sync::Arc;

use serde_json::Value;

use super::{Grid, Session, SessionError};
use crate::nodes::{NodeId, Point};
use crate::save::{
    Annotation, GraphDocument, KeyNodeClipboard, annotations_from_root, build_graph, load_graph, read_graph_payload,
    read_key_node_clipboard, write_graph, write_key_node_clipboard,
};

/// What a paste or import added; the new selection.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pasted {
    pub nodes: Vec<NodeId>,
    /// For the canvas to add, already moved into place.
    pub annotations: Vec<Annotation>,
}

fn position(annotation: &mut Annotation) -> (&mut i32, &mut i32) {
    match annotation {
        Annotation::Text(a) => (&mut a.x, &mut a.y),
        Annotation::Shape(a) => (&mut a.x, &mut a.y),
    }
}

/// Moves the annotations so that their average position is `origin`.
fn center_on(annotations: &mut [Annotation], origin: Point) {
    if annotations.is_empty() {
        return;
    }
    let count = annotations.len() as i64;
    let (mut x_sum, mut y_sum) = (0_i64, 0_i64);
    for annotation in annotations.iter_mut() {
        let (x, y) = position(annotation);
        x_sum += i64::from(*x);
        y_sum += i64::from(*y);
    }
    let offset = Point::new(
        origin.x.wrapping_sub((x_sum / count) as i32),
        origin.y.wrapping_sub((y_sum / count) as i32),
    );
    for annotation in annotations {
        let (x, y) = position(annotation);
        *x = x.wrapping_add(offset.x);
        *y = y.wrapping_add(offset.y);
    }
}

impl Session {
    /// The clipboard text for the selected nodes (with the links between them) and
    /// annotations.
    pub fn copy(&mut self, selected: &[NodeId], annotations: &[Annotation]) -> String {
        self.graph.serialize_node_ids = Some(selected.iter().copied().collect());
        let document = build_graph(&self.graph, &self.data);
        self.graph.serialize_node_ids = None;

        let mut json = write_graph(&document, false);
        if !annotations.is_empty()
            && let Ok(list) = serde_json::to_string(annotations)
            && json.ends_with('}')
        {
            json.pop();
            json.push_str(",\"Annotations\":");
            json.push_str(&list);
            json.push('}');
        }
        json
    }

    /// [`Session::copy`], then deletes the nodes. The canvas removes the annotations.
    pub fn cut(&mut self, selected: &[NodeId], annotations: &[Annotation]) -> String {
        let json = self.copy(selected, annotations);
        self.delete_nodes(selected);
        json
    }

    /// Pastes clipboard text (a fragment or a whole graph file) centered on `origin`.
    pub fn paste(&mut self, json: &str, origin: Point, grid: Grid) -> Result<Pasted, SessionError> {
        let document = read_graph_payload(json)?;
        let nodes = self.import(&document, origin, grid, false)?;
        let mut annotations = serde_json::from_str::<Value>(json)
            .ok()
            .and_then(|root| annotations_from_root(&root))
            .unwrap_or_default();
        center_on(&mut annotations, origin);
        Ok(Pasted { nodes, annotations })
    }

    /// Adds the nodes of `document` centered on `origin`. "Import graph" also applies its
    /// solver settings.
    pub fn import(
        &mut self,
        document: &GraphDocument,
        origin: Point,
        grid: Grid,
        apply_solver_settings: bool,
    ) -> Result<Vec<NodeId>, SessionError> {
        let data = Arc::get_mut(&mut self.data).ok_or(SessionError::DataShared)?;
        let batch = load_graph(&mut self.graph, data, document, apply_solver_settings)?;
        if !batch.nodes.is_empty() {
            let offset = grid.align_point(batch.import_offset(&self.graph, origin));
            batch.move_by(&mut self.graph, offset);
        }
        self.recalculate();
        Ok(batch.nodes)
    }

    /// "Copy key node status".
    pub fn copy_key_node(&self, id: NodeId) -> Option<String> {
        let node = self.graph.node(id)?;
        let status = KeyNodeClipboard {
            key_node: node.is_key_node(),
            title: node.key_node_title().to_string(),
        };
        Some(write_key_node_clipboard(&status, false))
    }

    /// "Paste key node status"; `false` if the text holds none.
    pub fn paste_key_node(&mut self, ids: &[NodeId], json: &str) -> bool {
        let Some(status) = read_key_node_clipboard(json) else {
            return false;
        };
        for &id in ids {
            self.set_key_node(id, status.key_node);
            self.set_key_node_title(id, &status.title);
        }
        true
    }
}
