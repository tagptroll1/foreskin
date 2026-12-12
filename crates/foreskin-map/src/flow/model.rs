//! What the flow solver takes and gives.

use std::collections::BTreeMap;

use crate::belts::NodeId;
use crate::geometry::TilePosition;

/// An item a belt gets put on, per second.
#[derive(Debug, Clone, PartialEq)]
pub struct Supply {
    pub node: NodeId,
    pub item: String,
    pub rate: f64,
}

/// An item a belt end takes off, per second; `None` takes all it gets. Without an item it takes
/// up to `rate` of all items together, in proportion to what arrives.
#[derive(Debug, Clone, PartialEq)]
pub struct Demand {
    pub node: NodeId,
    pub item: Option<String>,
    pub rate: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum FlowError {
    #[error("Belt loop at {}, {} is not supported", .tile.x, .tile.y)]
    Loop { tile: TilePosition },
}

/// What one belt, underground or splitter carries.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NodeFlow {
    /// Items per second, by item. A splitter: what leaves it.
    pub items: BTreeMap<String, f64>,
    /// What the belt can carry; a splitter: per output side.
    pub capacity: f64,
    /// A splitter only: what it takes in on the left and on the right input.
    pub splitter_in: [f64; 2],
    /// A splitter only: what it hands out on the left and on the right.
    pub splitter_out: [f64; 2],
}

impl NodeFlow {
    pub fn total(&self) -> f64 {
        self.items.values().sum()
    }

    pub fn item(&self, name: &str) -> f64 {
        self.items.get(name).copied().unwrap_or(0.0)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SupplyResult {
    /// What the supply could put out.
    pub offered: f64,
    /// What did not get onto the belts or through them.
    pub backed_up: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DemandResult {
    pub wanted: Option<f64>,
    pub delivered: f64,
}

impl DemandResult {
    /// What is missing; an unlimited demand misses nothing.
    pub fn unmet(&self) -> f64 {
        self.wanted.map_or(0.0, |wanted| (wanted - self.delivered).max(0.0))
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FlowResult {
    /// By node id.
    pub nodes: Vec<NodeFlow>,
    /// In the order of the supplies given.
    pub supplies: Vec<SupplyResult>,
    /// In the order of the demands given.
    pub demands: Vec<DemandResult>,
    pub errors: Vec<FlowError>,
}

impl FlowResult {
    pub fn node(&self, id: NodeId) -> Option<&NodeFlow> {
        self.nodes.get(id.0)
    }
}

/// A rate as shown on the map: up to one decimal, no trailing zero.
pub fn format_rate(rate: f64) -> String {
    let rounded = (rate * 10.0).round() / 10.0;
    let text = format!("{rounded:.1}");
    text.strip_suffix(".0").map_or(text.clone(), str::to_string)
}
