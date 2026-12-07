//! The production graph (`Models/ProductionGraph.cs`, `Models/Nodes/BaseNode.cs`).
//!
//! C# raises events on changes; here callers read the graph. Solving (`UpdateNodeValues`),
//! and save loading are not part of this module.

mod components;
mod edit;
mod rates;
mod recipes;
mod settings;
mod spoil_plant;

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Index;

use foreskin_data::model::QualityId;

use crate::links::{LinkId, NodeLink};
use crate::nodes::{Node, NodeDirection, NodeId, Point};
use crate::quality::ItemQualityPair;
use crate::selectors::{AssemblerStyle, FuelSelector, ModuleStyle};

pub use edit::GraphError;
pub use recipes::RecipeTotals;
pub use settings::{MAX_FACTORIES, MAX_INVENTORY_SLOTS, MAX_SET_FLOW, MAX_TILES, RateUnit};

const BORDER: Point = Point::new(200, 200);

/// An area of the canvas (`System.Drawing.Rectangle`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Nodes and the links between them, plus the settings that belong to a graph.
///
/// `graph[id]` reads a node or link and panics for an id that is not in the graph; the
/// methods taking a [`NodeId`] or [`LinkId`] and returning a value do the same.
#[derive(Debug, Clone)]
pub struct Graph {
    nodes: BTreeMap<NodeId, Node>,
    links: BTreeMap<LinkId, NodeLink>,
    next_node_id: i32,
    next_link_id: u32,

    pub rate_unit: RateUnit,
    pub default_node_direction: NodeDirection,
    pub default_to_simple_passthrough_nodes: bool,
    pub pause_updates: bool,
    /// Makes the solver pull on output nodes, preferring them over fewer factories. Any
    /// unconstrained production path can then leave a graph without solution.
    pub pull_output_nodes: bool,
    /// Base 10 exponent of the pull: the solver rewards output nodes with `10^power`.
    pub pull_output_nodes_power: f64,
    /// Base 10 exponent of the cost multiplier of low priority recipe nodes.
    pub low_priority_power: f64,
    pub enable_extra_productivity_for_non_miners: bool,
    pub max_quality_steps: u32,
    pub default_assembler_quality: Option<QualityId>,
    /// The assembler new recipe nodes start with (setting `DefaultAssemblerOption`).
    pub assembler_style: AssemblerStyle,
    /// The modules new recipe nodes start with (setting `DefaultModuleOption`).
    pub module_style: ModuleStyle,
    /// Remembers the fuels in use.
    pub fuel_selector: FuelSelector,
    /// When set, only these nodes (and the links between them) are saved.
    pub serialize_node_ids: Option<BTreeSet<NodeId>>,
}

impl Default for Graph {
    fn default() -> Self {
        Self::new()
    }
}

impl Graph {
    pub fn new() -> Self {
        Self {
            nodes: BTreeMap::new(),
            links: BTreeMap::new(),
            next_node_id: 0,
            next_link_id: 0,
            rate_unit: RateUnit::Per1Sec,
            default_node_direction: NodeDirection::Up,
            default_to_simple_passthrough_nodes: false,
            pause_updates: false,
            pull_output_nodes: false,
            // MainForm's defaults; the solver uses 10^power.
            pull_output_nodes_power: 1.0,
            low_priority_power: 2.0,
            enable_extra_productivity_for_non_miners: false,
            max_quality_steps: 0,
            default_assembler_quality: None,
            assembler_style: AssemblerStyle::default(),
            module_style: ModuleStyle::default(),
            fuel_selector: FuelSelector::new(),
            serialize_node_ids: None,
        }
    }

    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(&id)
    }

    /// For the parts of a node that do not affect its state: location, direction, key node
    /// and simple drawing.
    pub fn node_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.nodes.get_mut(&id)
    }

    pub fn link(&self, id: LinkId) -> Option<&NodeLink> {
        self.links.get(&id)
    }

    /// In order of creation.
    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.nodes.values()
    }

    /// In order of creation.
    pub fn links(&self) -> impl Iterator<Item = &NodeLink> {
        self.links.values()
    }

    /// Nodes that put out `item`.
    pub fn suppliers(&self, item: ItemQualityPair) -> impl Iterator<Item = &Node> {
        self.nodes().filter(move |n| n.outputs().contains(&item))
    }

    /// Nodes that take `item`.
    pub fn consumers(&self, item: ItemQualityPair) -> impl Iterator<Item = &Node> {
        self.nodes().filter(move |n| n.inputs().contains(&item))
    }

    /// The node positions with a border around them; empty without nodes.
    pub fn bounds(&self) -> Bounds {
        let xs = || self.nodes().map(|n| n.location.x);
        let ys = || self.nodes().map(|n| n.location.y);
        let (Some(x_min), Some(x_max)) = (xs().min(), xs().max()) else {
            return Bounds::default();
        };
        let (Some(y_min), Some(y_max)) = (ys().min(), ys().max()) else {
            return Bounds::default();
        };
        // C# int arithmetic wraps.
        Bounds {
            x: x_min.wrapping_sub(BORDER.x),
            y: y_min.wrapping_sub(BORDER.y),
            width: x_max.wrapping_sub(x_min).wrapping_add(2 * BORDER.x),
            height: y_max.wrapping_sub(y_min).wrapping_add(2 * BORDER.y),
        }
    }

    /// The nodes and links a save contains, see [`Graph::serialize_node_ids`].
    pub fn fragment(&self) -> (Vec<&Node>, Vec<&NodeLink>) {
        let included = |id: NodeId| self.serialize_node_ids.as_ref().is_none_or(|set| set.contains(&id));
        (
            self.nodes().filter(|n| included(n.id())).collect(),
            self.links()
                .filter(|l| included(l.supplier()) && included(l.consumer()))
                .collect(),
        )
    }
}

impl Index<NodeId> for Graph {
    type Output = Node;

    fn index(&self, id: NodeId) -> &Node {
        &self.nodes[&id]
    }
}

impl Index<LinkId> for Graph {
    type Output = NodeLink;

    fn index(&self, id: LinkId) -> &NodeLink {
        &self.links[&id]
    }
}
