//! What is set on a planned underground belt or splitter beyond where it stands.

use serde::{Deserialize, Serialize};

pub use crate::snapshot::{Priority, UndergroundKind};

/// Saved in the `.fmap` as `{"type": "splitter", ...}`; the field is optional.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Settings {
    Underground {
        kind: UndergroundKind,
    },
    Splitter {
        #[serde(default)]
        input_priority: Priority,
        #[serde(default)]
        output_priority: Priority,
        /// Item name. Set, the output priority side is the filter side, as in the game.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        filter: Option<String>,
    },
}

impl Settings {
    /// The settings a new entity of this prototype type starts with.
    pub fn for_kind(kind: &str) -> Option<Self> {
        match kind {
            "underground-belt" => Some(Self::Underground {
                kind: UndergroundKind::Input,
            }),
            "splitter" => Some(Self::splitter()),
            _ => None,
        }
    }

    /// A splitter without priorities or filter.
    pub fn splitter() -> Self {
        Self::Splitter {
            input_priority: Priority::None,
            output_priority: Priority::None,
            filter: None,
        }
    }

    /// With a filter the output priority names the filter side: `None` becomes `Left`.
    pub fn normalized(self) -> Self {
        match self {
            Self::Splitter {
                input_priority,
                output_priority: Priority::None,
                filter: Some(filter),
            } => Self::Splitter {
                input_priority,
                output_priority: Priority::Left,
                filter: Some(filter),
            },
            other => other,
        }
    }

    /// The same settings with the underground kind swapped; other settings are returned as
    /// they are.
    pub fn flipped(&self) -> Self {
        match self {
            Self::Underground { kind } => Self::Underground {
                kind: match kind {
                    UndergroundKind::Input => UndergroundKind::Output,
                    UndergroundKind::Output => UndergroundKind::Input,
                },
            },
            other => other.clone(),
        }
    }
}
