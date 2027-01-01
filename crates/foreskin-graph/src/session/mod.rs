//! The editing layer the canvas calls (`Graph/*`, and the UI independent editing parts of
//! `ProductionGraphView`): commands that change the graph and recalculate it, the view models
//! nodes are drawn from, the clipboard and autoconnect.
//!
//! The canvas redraws from [`Session::node_view`] and [`Session::link_view`] each frame, so the
//! C# live view model objects are plain snapshots here. What it has to react to (a selected
//! node going away) comes from [`Session::take_events`].

mod autoconnect;
mod clipboard;
mod commands;
mod copy_options;
mod format;
mod grid;
mod new_node;
mod per_machine;
mod recipe_edit;
mod view;

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use foreskin_data::model::DataCache;

use crate::graph::{Graph, GraphError};
use crate::links::LinkId;
use crate::nodes::{NodeId, NodeState};
use crate::save::{LoadError, SaveError, ViewerDocument, apply_viewer_settings, load_graph};
use crate::solver::SolveError;

pub use clipboard::Pasted;
pub use copy_options::{PasteAvailability, PasteSelection};
pub use format::{building_count_text, building_quantity_to_text, double_to_energy, double_to_string};
pub use grid::Grid;
pub use new_node::{Connect, NewNode, linked_direction};
pub use recipe_edit::{Fix, ModuleTarget};
pub use view::{
    BeaconView, FlowState, LinkView, NodeIcon, NodeView, NodeViewKind, RecipeView, Rgb, TabBorder, TabView,
};

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error(transparent)]
    Graph(#[from] GraphError),
    #[error(transparent)]
    Load(#[from] LoadError),
    #[error(transparent)]
    Save(#[from] SaveError),
    /// Loading adds "missing" objects to the data, which needs the only reference to it.
    #[error("the data cache is shared and cannot be changed")]
    DataShared,
}

/// What changed since the last [`Session::take_events`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionEvent {
    NodeAdded(NodeId),
    NodeRemoved(NodeId),
    LinkAdded(LinkId),
    LinkRemoved(LinkId),
    /// The node's state or links changed.
    NodeStateChanged(NodeId),
    /// Rates were recalculated.
    ValuesUpdated,
    /// Everything was removed; node ids start over.
    Cleared,
}

type NodeSummary = (NodeState, Vec<LinkId>, Vec<LinkId>);

pub struct Session {
    graph: Graph,
    data: Arc<DataCache>,
    epoch: u32,
    solve_errors: Vec<SolveError>,
    known_nodes: BTreeMap<NodeId, NodeSummary>,
    known_links: BTreeSet<LinkId>,
    events: Vec<SessionEvent>,
}

impl Session {
    /// A session over `graph`, which may already have nodes.
    pub fn new(graph: Graph, data: Arc<DataCache>) -> Self {
        let mut session = Self {
            graph,
            data,
            epoch: 1,
            solve_errors: Vec::new(),
            known_nodes: BTreeMap::new(),
            known_links: BTreeSet::new(),
            events: Vec::new(),
        };
        session.sync();
        session.events.clear();
        session
    }

    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    pub fn data(&self) -> &DataCache {
        &self.data
    }

    /// The data, for changing what is enabled; `None` while another reference to it exists.
    pub fn data_mut(&mut self) -> Option<&mut DataCache> {
        Arc::get_mut(&mut self.data)
    }

    /// Changes when the graph is cleared, after which old node ids name other nodes.
    pub fn epoch(&self) -> u32 {
        self.epoch
    }

    pub fn paused(&self) -> bool {
        self.graph.pause_updates
    }

    /// Pauses or resumes recalculation; resuming recalculates.
    pub fn set_paused(&mut self, paused: bool) {
        self.graph.pause_updates = paused;
        self.recalculate();
    }

    /// The components without solution of the last recalculation.
    pub fn solve_errors(&self) -> &[SolveError] {
        &self.solve_errors
    }

    pub fn take_events(&mut self) -> Vec<SessionEvent> {
        std::mem::take(&mut self.events)
    }

    /// Solves the changed parts of the graph, unless paused.
    pub fn recalculate(&mut self) {
        if !self.paused() {
            self.solve_errors = self.graph.update_node_values(&self.data);
            self.graph.update_node_states(&self.data, false);
            self.sync();
            self.events.push(SessionEvent::ValuesUpdated);
        } else {
            self.sync();
        }
    }

    /// Changes the graph in a way no command covers (settings such as the rate unit), then
    /// recalculates.
    pub fn update<R>(&mut self, change: impl FnOnce(&mut Graph, &DataCache) -> R) -> R {
        let result = change(&mut self.graph, &self.data);
        self.graph.update_node_states(&self.data, true);
        self.recalculate();
        result
    }

    /// Goes back to the nodes and links of `snapshot`, a clone of this session's graph at an
    /// earlier time (undo and redo): see [`Graph::restore_nodes`]. Everything is solved again
    /// and the events tell the canvas what came and went; the epoch stays.
    pub fn restore_graph(&mut self, snapshot: &Graph) {
        self.graph.restore_nodes(snapshot);
        self.graph.update_node_states(&self.data, true);
        // Errors of the graph before are not those of this one, solved or not.
        self.solve_errors.clear();
        self.recalculate();
    }

    pub fn clear(&mut self) {
        self.graph.clear();
        self.epoch = self.epoch.wrapping_add(1).max(1);
        self.solve_errors.clear();
        self.known_nodes.clear();
        self.known_links.clear();
        self.events.push(SessionEvent::Cleared);
    }

    /// Replaces the graph with that of a graph file, applying its settings.
    pub fn open(&mut self, document: &ViewerDocument) -> Result<(), SessionError> {
        self.open_with(document, true).map(|_| ())
    }

    /// Like [`Self::open`]; without `set_enables` the data keeps its own enabled objects
    /// (`LoadFromSaveDocument(.., setEnablesFromJson: false)`). Returns the new id of every
    /// node by its id in `document` ([`crate::save::Batch::ids`]).
    pub fn open_with(
        &mut self,
        document: &ViewerDocument,
        set_enables: bool,
    ) -> Result<HashMap<i32, NodeId>, SessionError> {
        if Arc::get_mut(&mut self.data).is_none() {
            return Err(SessionError::DataShared);
        }
        self.clear();
        let data = Arc::get_mut(&mut self.data).ok_or(SessionError::DataShared)?;
        if let Some(ui) = &document.ui {
            apply_viewer_settings(&mut self.graph, data, ui, set_enables);
        }
        let result = load_graph(&mut self.graph, data, &document.graph, true);
        self.recalculate();
        result.map(|batch| batch.ids).map_err(SessionError::from)
    }

    /// Records the events for what differs from the last call.
    fn sync(&mut self) {
        let links: BTreeSet<LinkId> = self.graph.links().map(|l| l.id()).collect();
        let nodes: BTreeMap<NodeId, NodeSummary> = self
            .graph
            .nodes()
            .map(|n| {
                let summary = (n.state(), n.input_links().to_vec(), n.output_links().to_vec());
                (n.id(), summary)
            })
            .collect();

        for &id in self.known_links.difference(&links) {
            self.events.push(SessionEvent::LinkRemoved(id));
        }
        for &id in self.known_nodes.keys().filter(|id| !nodes.contains_key(id)) {
            self.events.push(SessionEvent::NodeRemoved(id));
        }
        for (&id, summary) in &nodes {
            match self.known_nodes.get(&id) {
                None => self.events.push(SessionEvent::NodeAdded(id)),
                Some(old) if old != summary => self.events.push(SessionEvent::NodeStateChanged(id)),
                Some(_) => {}
            }
        }
        for &id in links.difference(&self.known_links) {
            self.events.push(SessionEvent::LinkAdded(id));
        }
        self.known_nodes = nodes;
        self.known_links = links;
    }
}
