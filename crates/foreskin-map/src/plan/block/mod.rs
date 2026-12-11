//! Blocks: planned machines grouped to stand for one graph recipe node.
//!
//! [`model`] is what is saved, [`ports`] where the ports of a block sit, [`group`] making,
//! breaking and placing blocks, [`layout`] the grid a new block is placed in and [`link`] the
//! abstract links between ports. Rates need the preset and are the app's.

pub mod group;
pub mod layout;
pub mod link;
pub mod model;
pub mod ports;

pub use layout::{GridSpec, default_columns, grid, grid_size};
pub use link::link_rates;
pub use model::{Block, BlockError, BlockId, Flow, LinkTarget, Marker, PlanLink, Port, PortKind, PortRef, RecipeIo};
pub use ports::{generate_ports, nearest_slot, port_tiles, ring};
