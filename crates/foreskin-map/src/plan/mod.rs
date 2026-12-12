//! The planned layout: buildings put on the tile grid beside what the save has built, kept in
//! the `.fmap` file next to the graph. Pure data and commands; the app only draws them.
//!
//! [`model`] is what is saved, [`footprint`] the grid, [`rules`] where something may stand,
//! [`commands`] and [`clipboard`] what changes a plan, [`look`] how an entry is drawn and
//! described, [`file`] the `.fmap` format.

pub mod block;
pub mod clipboard;
pub mod commands;
pub mod file;
pub mod footprint;
pub mod look;
pub mod model;
pub mod rules;
pub mod settings;

#[cfg(test)]
mod testing;

pub use block::{Block, BlockError, BlockId, Flow, GridSpec, LinkTarget, PlanLink, PortKind, PortRef, RecipeIo};
pub use clipboard::Clipboard;
pub use commands::NewEntity;
pub use footprint::Footprint;
pub use look::{BeltTiles, describe_planned, is_crafter, is_plannable, plan_variants};
pub use model::{BeltPort, Plan, PlanDirection, PlanId, PlanSurface, PlannedEntity, SaveRef};
pub use rules::{PlanError, Site};
pub use settings::{Priority, Settings, UndergroundKind};
