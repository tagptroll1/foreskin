//! Graph nodes (`Models/Nodes/*`): the common part and one variant per C# node class.
//!
//! Anything that needs the node's links, the graph's settings or a change of state goes
//! through [`Graph`](crate::graph::Graph).

mod item_quality;
mod passthrough;
mod recipe;

use foreskin_data::model::{DataCache, DataObject};

use crate::links::LinkId;
use crate::quality::ItemQualityPair;

pub use item_quality::{ItemNode, item_errors, item_warnings};
pub use passthrough::{PassthroughNode, passthrough_errors};
pub use recipe::RecipeNode;

/// The C# `NodeID`; stored in `.fjson` saves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub i32);

/// Canvas position in graph units (`System.Drawing.Point`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RateType {
    #[default]
    Auto,
    Manual,
}

/// Ordered by severity, as the C# enum.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum NodeState {
    #[default]
    Clean,
    MissingLink,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum NodeDirection {
    #[default]
    Up,
    Down,
}

/// A set of a node's error or warning bits; their meaning depends on the node kind.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Flags(pub u16);

impl Flags {
    pub const NONE: Flags = Flags(0);

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn contains(self, other: Flags) -> bool {
        self.0 & other.0 == other.0
    }

    pub fn insert(&mut self, other: Flags) {
        self.0 |= other.0;
    }
}

/// A one-click fix offered for a node with errors (the keys of C# `GetErrorResolutions`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    DeleteNode,
    DeleteInvalidLinks,
}

impl Resolution {
    pub fn label(self) -> &'static str {
        match self {
            Self::DeleteNode => "Delete node",
            Self::DeleteInvalidLinks => "Delete invalid links",
        }
    }
}

#[derive(Debug, Clone)]
pub enum NodeKind {
    /// Produces its item from nothing.
    Supplier(ItemNode),
    /// Takes its item out of the graph.
    Consumer(ItemNode),
    /// Joins and splits the flow of one item.
    Passthrough(PassthroughNode),
    /// Placeholder holding only what link checks read.
    Recipe(RecipeNode),
    /// Placeholder without inputs or outputs.
    Spoil,
    /// Placeholder without inputs or outputs.
    Plant,
}

impl NodeKind {
    pub fn inputs(&self) -> &[ItemQualityPair] {
        match self {
            Self::Consumer(node) => std::slice::from_ref(&node.item),
            Self::Passthrough(node) => std::slice::from_ref(&node.item),
            Self::Recipe(node) => &node.inputs,
            Self::Supplier(_) | Self::Spoil | Self::Plant => &[],
        }
    }

    pub fn outputs(&self) -> &[ItemQualityPair] {
        match self {
            Self::Supplier(node) => std::slice::from_ref(&node.item),
            Self::Passthrough(node) => std::slice::from_ref(&node.item),
            Self::Recipe(node) => &node.outputs,
            Self::Consumer(_) | Self::Spoil | Self::Plant => &[],
        }
    }

    /// Recomputes the node's error and warning sets and returns the resulting state.
    fn evaluate(&mut self, data: &DataCache, links_valid: bool, links_connected: bool) -> NodeState {
        match self {
            Self::Supplier(node) | Self::Consumer(node) => node.evaluate(data, links_valid, links_connected),
            Self::Passthrough(node) => node.evaluate(links_valid, links_connected),
            Self::Recipe(_) | Self::Spoil | Self::Plant => match (links_valid, links_connected) {
                (false, _) => NodeState::Error,
                (true, false) => NodeState::MissingLink,
                (true, true) => NodeState::Clean,
            },
        }
    }
}

#[derive(Debug, Clone)]
pub struct Node {
    id: NodeId,
    pub location: Point,
    pub direction: NodeDirection,
    kind: NodeKind,
    key_node: bool,
    key_node_title: String,
    pub(crate) rate_type: RateType,
    pub(crate) desired_rate_per_sec: f64,
    pub(crate) actual_rate_per_sec: f64,
    pub(crate) state: NodeState,
    pub(crate) clean: bool,
    pub(crate) input_links: Vec<LinkId>,
    pub(crate) output_links: Vec<LinkId>,
}

impl Node {
    pub(crate) fn new(id: NodeId, kind: NodeKind, location: Point, direction: NodeDirection) -> Self {
        Self {
            id,
            location,
            direction,
            kind,
            key_node: false,
            key_node_title: String::new(),
            rate_type: RateType::Auto,
            desired_rate_per_sec: 0.0,
            actual_rate_per_sec: 0.0,
            state: NodeState::Clean,
            clean: false,
            input_links: Vec::new(),
            output_links: Vec::new(),
        }
    }

    pub fn id(&self) -> NodeId {
        self.id
    }

    pub fn kind(&self) -> &NodeKind {
        &self.kind
    }

    pub fn rate_type(&self) -> RateType {
        self.rate_type
    }

    pub fn desired_rate_per_sec(&self) -> f64 {
        self.desired_rate_per_sec
    }

    pub fn actual_rate_per_sec(&self) -> f64 {
        self.actual_rate_per_sec
    }

    pub fn state(&self) -> NodeState {
        self.state
    }

    /// Unchanged (values and links) since the last solve.
    pub fn is_clean(&self) -> bool {
        self.clean
    }

    /// Links supplying this node, oldest first.
    pub fn input_links(&self) -> &[LinkId] {
        &self.input_links
    }

    /// Links fed by this node, oldest first.
    pub fn output_links(&self) -> &[LinkId] {
        &self.output_links
    }

    pub fn inputs(&self) -> &[ItemQualityPair] {
        self.kind.inputs()
    }

    pub fn outputs(&self) -> &[ItemQualityPair] {
        self.kind.outputs()
    }

    /// Amount of `item` taken in per unit of the node's solver variable; `None` for nodes
    /// that cannot consume (C# throws). Recipe, spoil and plant nodes are not ported yet.
    pub fn input_rate_for(&self, _item: ItemQualityPair) -> Option<f64> {
        match self.kind {
            NodeKind::Consumer(_) | NodeKind::Passthrough(_) => Some(1.0),
            NodeKind::Supplier(_) | NodeKind::Recipe(_) | NodeKind::Spoil | NodeKind::Plant => None,
        }
    }

    /// Amount of `item` put out per unit of the node's solver variable; `None` for nodes
    /// that cannot supply (C# throws). Recipe, spoil and plant nodes are not ported yet.
    pub fn output_rate_for(&self, _item: ItemQualityPair) -> Option<f64> {
        match self.kind {
            NodeKind::Supplier(_) | NodeKind::Passthrough(_) => Some(1.0),
            NodeKind::Consumer(_) | NodeKind::Recipe(_) | NodeKind::Spoil | NodeKind::Plant => None,
        }
    }

    pub fn is_key_node(&self) -> bool {
        self.key_node
    }

    pub fn key_node_title(&self) -> &str {
        &self.key_node_title
    }

    /// Marking a key node titles it with its id; unmarking drops the title.
    pub fn set_key_node(&mut self, key_node: bool) {
        self.key_node = key_node;
        self.key_node_title = if key_node { self.id.0.to_string() } else { String::new() };
    }

    /// Ignored unless this is a key node.
    pub fn set_key_node_title(&mut self, title: impl Into<String>) {
        if self.key_node {
            self.key_node_title = title.into();
        }
    }

    /// Ignored unless this is a passthrough node.
    pub fn set_simple_draw(&mut self, simple_draw: bool) {
        if let NodeKind::Passthrough(node) = &mut self.kind {
            node.simple_draw = simple_draw;
        }
    }

    pub(crate) fn update_state(&mut self, data: &DataCache, links_valid: bool, links_connected: bool) {
        self.state = self.kind.evaluate(data, links_valid, links_connected);
    }

    pub fn errors(&self, data: &DataCache) -> Vec<String> {
        match &self.kind {
            NodeKind::Supplier(node) | NodeKind::Consumer(node) => node.error_messages(data),
            NodeKind::Passthrough(node) => node.error_messages(),
            NodeKind::Recipe(_) | NodeKind::Spoil | NodeKind::Plant => Vec::new(),
        }
    }

    pub fn warnings(&self, data: &DataCache) -> Vec<String> {
        match &self.kind {
            NodeKind::Supplier(node) | NodeKind::Consumer(node) => node.warning_messages(data),
            // Passthrough nodes never have the warning state.
            NodeKind::Passthrough(_) | NodeKind::Recipe(_) | NodeKind::Spoil | NodeKind::Plant => Vec::new(),
        }
    }

    /// The C# `ToString`.
    pub fn describe(&self, data: &DataCache) -> String {
        let for_item = |label: &str, pair: ItemQualityPair| {
            format!(
                "{label} for: {} ({})",
                data[pair.item].name(),
                data[pair.quality].name()
            )
        };
        match &self.kind {
            NodeKind::Supplier(node) => for_item("Supply node", node.item),
            NodeKind::Consumer(node) => for_item("Consumption node", node.item),
            NodeKind::Passthrough(node) => for_item("Passthrough node", node.item),
            NodeKind::Recipe(_) => "Recipe node".to_string(),
            NodeKind::Spoil => "Spoil node".to_string(),
            NodeKind::Plant => "Plant node".to_string(),
        }
    }
}
