//! Links between nodes (`NodeLink.cs`) and the rules for them (`LinkChecker.cs`).

mod checker;

use crate::nodes::NodeId;
use crate::quality::ItemQualityPair;

pub use checker::{is_possible_connection, temperature_range};

/// Identifies a link within its graph; not saved (C# refers to links by object).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LinkId(pub u32);

/// Which side of a node: its inputs or its outputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkType {
    Input,
    Output,
}

/// An item flowing from an output of `supplier` to an input of `consumer`.
#[derive(Debug, Clone)]
pub struct NodeLink {
    pub(crate) id: LinkId,
    pub(crate) supplier: NodeId,
    pub(crate) consumer: NodeId,
    pub(crate) item: ItemQualityPair,
    pub(crate) throughput_per_sec: f64,
    pub(crate) valid: bool,
}

impl NodeLink {
    pub fn id(&self) -> LinkId {
        self.id
    }

    pub fn supplier(&self) -> NodeId {
        self.supplier
    }

    pub fn consumer(&self) -> NodeId {
        self.consumer
    }

    pub fn item(&self) -> ItemQualityPair {
        self.item
    }

    pub fn throughput_per_sec(&self) -> f64 {
        self.throughput_per_sec
    }

    /// Decided when the link is created: item and recipe temperatures cannot change.
    pub fn is_valid(&self) -> bool {
        self.valid
    }
}
