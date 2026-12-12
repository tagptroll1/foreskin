//! An entity placed on a surface.

use serde::{Deserialize, Serialize};

use super::PrototypeId;
use crate::geometry::{Direction, Position};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entity {
    pub prototype: PrototypeId,
    pub position: Position,
    pub direction: Direction,
    pub details: EntityDetails,
}

/// What is set on an entity beyond its placement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EntityDetails {
    Plain,
    /// A crafting machine with a recipe set.
    Crafter {
        recipe: String,
    },
    UndergroundBelt {
        kind: UndergroundKind,
    },
    Splitter {
        input_priority: Priority,
        output_priority: Priority,
        /// Item name.
        filter: Option<String>,
    },
    Inserter {
        pickup: Position,
        drop: Position,
        /// 0 when not overridden.
        stack_size_override: u32,
    },
    Resource {
        amount: u64,
    },
}

impl EntityDetails {
    /// The hand size a built inserter was set to; `None` when not overridden or not an inserter.
    pub fn hand_override(&self) -> Option<u32> {
        match self {
            Self::Inserter {
                stack_size_override, ..
            } if *stack_size_override > 0 => Some(*stack_size_override),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UndergroundKind {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    #[default]
    None,
    Left,
    Right,
}
