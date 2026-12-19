//! Graph nodes (`Models/Nodes/*`): the common part and one variant per C# node class.
//!
//! Anything that needs the node's links, the graph's settings or a change of state goes
//! through [`Graph`](crate::graph::Graph).

mod carrier;
mod item_quality;
mod passthrough;
mod plant;
mod recipe;
mod spoil;

use foreskin_data::model::{DataCache, DataObject, FRange};

use crate::links::{LinkId, LinkType};
use crate::quality::ItemQualityPair;

pub use carrier::{CarrierKind, CarrierOverride};
pub use item_quality::{ItemNode, item_errors, item_warnings};
pub use passthrough::{PassthroughNode, passthrough_errors};
pub use plant::{PlantNode, plant_errors};
pub use recipe::{RecipeNode, recipe_errors, recipe_warnings};
pub use spoil::{SpoilNode, spoil_errors};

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
pub struct Flags(pub u32);

impl Flags {
    pub const NONE: Flags = Flags(0);

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn contains(self, other: Flags) -> bool {
        self.0 & other.0 == other.0
    }

    /// Whether any of the bits of `other` is set.
    pub fn intersects(self, other: Flags) -> bool {
        self.0 & other.0 != 0
    }

    pub fn insert(&mut self, other: Flags) {
        self.0 |= other.0;
    }
}

impl std::ops::BitOr for Flags {
    type Output = Flags;

    fn bitor(self, other: Flags) -> Flags {
        Flags(self.0 | other.0)
    }
}

/// A one-click fix offered for a node with errors (the keys of C# `GetErrorResolutions`).
/// The fixes of recipe nodes other than deleting the node or its invalid links are not here
/// yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolution {
    DeleteNode,
    DeleteInvalidLinks,
    /// Spoil nodes: use the item's current spoil result.
    UpdateSpoilResult,
    /// Plant nodes: use the seed's current plant process.
    UpdatePlantResult,
}

impl Resolution {
    pub fn label(self) -> &'static str {
        match self {
            Self::DeleteNode => "Delete node",
            Self::DeleteInvalidLinks => "Delete invalid links",
            Self::UpdateSpoilResult => "Update spoil result",
            Self::UpdatePlantResult => "Update plant results",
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
    /// Makes an item with a recipe (assembler, modules, beacons, fuel).
    Recipe(Box<RecipeNode>),
    /// Turns an item into its spoil result.
    Spoil(SpoilNode),
    /// Grows a seed into the products of its plant process.
    Plant(PlantNode),
}

impl NodeKind {
    pub fn inputs(&self) -> &[ItemQualityPair] {
        match self {
            Self::Consumer(node) => std::slice::from_ref(&node.item),
            Self::Passthrough(node) => std::slice::from_ref(&node.item),
            Self::Recipe(node) => &node.inputs,
            Self::Spoil(node) => std::slice::from_ref(&node.input),
            Self::Plant(node) => std::slice::from_ref(&node.seed),
            Self::Supplier(_) => &[],
        }
    }

    pub fn outputs(&self) -> &[ItemQualityPair] {
        match self {
            Self::Supplier(node) => std::slice::from_ref(&node.item),
            Self::Passthrough(node) => std::slice::from_ref(&node.item),
            Self::Recipe(node) => &node.outputs,
            Self::Spoil(node) => std::slice::from_ref(&node.output),
            Self::Plant(node) => &node.outputs,
            Self::Consumer(_) => &[],
        }
    }

    /// Recomputes the node's error and warning sets and returns the resulting state.
    /// `fuel_temperatures` is what reaches a temperature dependent fuel burner.
    fn evaluate(
        &mut self,
        data: &DataCache,
        links_valid: bool,
        links_connected: bool,
        fuel_temperatures: FRange,
    ) -> NodeState {
        match self {
            Self::Supplier(node) | Self::Consumer(node) => node.evaluate(data, links_valid, links_connected),
            Self::Passthrough(node) => node.evaluate(links_valid, links_connected),
            Self::Recipe(node) => node.evaluate(data, links_valid, links_connected, fuel_temperatures),
            Self::Spoil(node) => node.evaluate(data, links_valid, links_connected),
            Self::Plant(node) => node.evaluate(data, links_valid, links_connected),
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
    /// Built in game; only changes how the node is drawn, never how it solves.
    completed: bool,
    /// Per-tab belt / inserter choices for the badges; display only.
    carrier_overrides: Vec<CarrierOverride>,
    pub(crate) rate_type: RateType,
    /// Flow rate set by hand; recipe, spoil and plant nodes derive theirs from
    /// `desired_set_value`.
    pub(crate) desired_rate_per_sec: f64,
    pub(crate) desired_set_value: f64,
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
            completed: false,
            carrier_overrides: Vec::new(),
            rate_type: RateType::Auto,
            desired_rate_per_sec: 0.0,
            desired_set_value: 0.0,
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

    pub(crate) fn kind_mut(&mut self) -> &mut NodeKind {
        &mut self.kind
    }

    /// The value set by hand, kept apart from [`Node::desired_rate_per_sec`]: for recipe,
    /// spoil and plant nodes the number of buildings, slots or tiles.
    pub fn desired_set_value(&self) -> f64 {
        self.desired_set_value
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
    /// that cannot consume it (C# throws).
    pub fn input_rate_for(&self, item: ItemQualityPair) -> Option<f64> {
        match &self.kind {
            NodeKind::Consumer(_) | NodeKind::Passthrough(_) | NodeKind::Spoil(_) | NodeKind::Plant(_) => Some(1.0),
            NodeKind::Recipe(node) => node.input_rate_for(item),
            NodeKind::Supplier(_) => None,
        }
    }

    /// Amount of `item` put out per unit of the node's solver variable; `None` for nodes
    /// that cannot supply it (C# throws).
    pub fn output_rate_for(&self, item: ItemQualityPair) -> Option<f64> {
        match &self.kind {
            NodeKind::Supplier(_) | NodeKind::Passthrough(_) | NodeKind::Spoil(_) => Some(1.0),
            NodeKind::Plant(node) => node.output_rate_for(item),
            NodeKind::Recipe(node) => node.output_rate_for(item),
            NodeKind::Consumer(_) => None,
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

    pub fn is_completed(&self) -> bool {
        self.completed
    }

    pub fn set_completed(&mut self, completed: bool) {
        self.completed = completed;
    }

    /// Every override, including those of tabs the node no longer has.
    pub fn carrier_overrides(&self) -> &[CarrierOverride] {
        &self.carrier_overrides
    }

    pub fn carrier_override(&self, side: LinkType, item: ItemQualityPair) -> Option<&CarrierOverride> {
        self.carrier_overrides.iter().find(|o| o.side == side && o.item == item)
    }

    /// `name` of `None` clears the choice.
    pub fn set_carrier(&mut self, side: LinkType, item: ItemQualityPair, kind: CarrierKind, name: Option<&str>) {
        carrier::set(&mut self.carrier_overrides, side, item, kind, name);
    }

    pub fn set_carrier_overrides(&mut self, overrides: Vec<CarrierOverride>) {
        self.carrier_overrides = overrides;
    }

    /// Ignored unless this is a passthrough node.
    pub fn set_simple_draw(&mut self, simple_draw: bool) {
        if let NodeKind::Passthrough(node) = &mut self.kind {
            node.simple_draw = simple_draw;
        }
    }

    /// `fuel_temperatures`: the range of what reaches the node's fuel input, see
    /// `temperature_range`; only recipe nodes of temperature dependent fuel burners read it.
    pub(crate) fn update_state(
        &mut self,
        data: &DataCache,
        links_valid: bool,
        links_connected: bool,
        fuel_temperatures: FRange,
    ) {
        self.state = self
            .kind
            .evaluate(data, links_valid, links_connected, fuel_temperatures);
    }

    pub fn errors(&self, data: &DataCache) -> Vec<String> {
        match &self.kind {
            NodeKind::Supplier(node) | NodeKind::Consumer(node) => node.error_messages(data),
            NodeKind::Passthrough(node) => node.error_messages(),
            NodeKind::Recipe(node) => node.error_messages(data),
            NodeKind::Spoil(node) => node.error_messages(data),
            NodeKind::Plant(node) => node.error_messages(data),
        }
    }

    pub fn warnings(&self, data: &DataCache) -> Vec<String> {
        match &self.kind {
            NodeKind::Supplier(node) | NodeKind::Consumer(node) => node.warning_messages(data),
            NodeKind::Recipe(node) => node.warning_messages(),
            // Passthrough, spoil and plant nodes never have the warning state.
            NodeKind::Passthrough(_) | NodeKind::Spoil(_) | NodeKind::Plant(_) => Vec::new(),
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
            NodeKind::Recipe(node) => format!(
                "Recipe node for: {} ({})",
                data[node.recipe().recipe].name(),
                data[node.recipe().quality].name()
            ),
            NodeKind::Spoil(node) => format!(
                "Spoil node for: {} ({}) to {} ({})",
                data[node.input.item].name(),
                data[node.input.quality].name(),
                data[node.output.item].name(),
                data[node.output.quality].name()
            ),
            NodeKind::Plant(node) => for_item("Plant Growth node", node.seed),
        }
    }
}
