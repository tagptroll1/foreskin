//! Belts: drawing them on the plan and the graph they make.
//!
//! [`path`] turns a drag into belt tiles, [`draw`] puts them (and undergrounds and splitters) in
//! a plan, [`piece`] reads belt-like entities of a plan or of the built map, [`graph`] joins them
//! into a directed graph, [`follow`] walks a belt line in it and [`connect`] finds the ports
//! that belts join. [`tier`] knows the belt prototypes of a map.
//!
//! Assumption: a belt is one flow of up to both lanes at its tier's speed; lanes are not
//! modelled.

pub mod connect;
pub mod draw;
pub mod follow;
pub mod graph;
pub mod path;
pub mod piece;
pub mod tier;

#[cfg(test)]
mod tests;

pub use connect::connected_ports;
pub use draw::{Drawn, TileState, underground_output_tile};
pub use graph::{BeltGraph, Edge, Entry, Node, NodeId, Side, side_of};
pub use path::{End, PathTile, inward, l_path, path_between, stepped};
pub use piece::{Kind, Origin, Piece, built_pieces, planned_pieces};
pub use tier::{belt_tiers, items_per_second, label, sibling};
