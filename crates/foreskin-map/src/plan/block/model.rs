//! What a block is. A block groups planned crafting machines of one kind with one recipe; its
//! ports are derived from the recipe, and only what the user chose (where a port sits, what is
//! linked) is stored.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::geometry::TilePosition;
use crate::plan::model::PlanId;

/// Unique within a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BlockId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PortKind {
    Input,
    Output,
}

/// An item or a fluid a recipe takes or makes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Flow {
    pub name: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fluid: bool,
}

impl Flow {
    pub fn item(name: &str) -> Self {
        Self {
            name: name.into(),
            fluid: false,
        }
    }

    pub fn fluid(name: &str) -> Self {
        Self {
            name: name.into(),
            fluid: true,
        }
    }
}

/// What a recipe takes and makes, in the recipe's order. The app reads it from the preset.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecipeIo {
    pub inputs: Vec<Flow>,
    pub outputs: Vec<Flow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Port {
    pub kind: PortKind,
    pub flow: Flow,
    /// Where the user dragged the port: a cell of the block's outline ring, see
    /// [`super::ports::ring`]. `None` leaves it at the default place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    pub id: BlockId,
    pub name: String,
    pub members: Vec<PlanId>,
    /// The recipe of every member.
    pub recipe: Option<String>,
    /// The entity prototype of every member.
    pub machine: Option<String>,
    /// The graph recipe node this block stands for; a plain number, the app knows the graph.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph_node: Option<u32>,
    /// Inputs first, then outputs, both in recipe order.
    pub ports: Vec<Port>,
}

/// One port of one block; `port` indexes [`Block::ports`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PortRef {
    pub block: BlockId,
    pub port: u32,
}

/// A place on the ground that provides or takes an item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marker {
    pub flow: Flow,
    pub position: TilePosition,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkTarget {
    Port(PortRef),
    /// Feeds the input port the link is `from`.
    Source(Marker),
    /// Takes from the output port the link is `from`.
    Sink(Marker),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanLink {
    pub from: PortRef,
    pub to: LinkTarget,
}

/// Why a block command was refused, as the app shows it.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BlockError {
    #[error("A block needs machines of one kind with one recipe")]
    NotOneKind,
    #[error("Already in a block")]
    Taken,
    #[error("No such block")]
    Unknown,
    #[error("A link joins an output to an input")]
    Direction,
    #[error("The ports carry different items")]
    ItemMismatch,
    #[error("Those are linked already")]
    Duplicate,
    #[error("A block cannot feed itself")]
    SameBlock,
}

impl Block {
    pub fn port(&self, index: u32) -> Option<&Port> {
        self.ports.get(usize::try_from(index).ok()?)
    }

    /// The ports of one kind with their indices.
    pub fn ports_of(&self, kind: PortKind) -> impl Iterator<Item = (u32, &Port)> {
        let numbered = (0..).zip(&self.ports);
        numbered.filter(move |(_, port)| port.kind == kind)
    }
}
