//! Production graph model, node types, LP solver and `.fjson` graph saves.
//! Port of `reference/foreman2/Foreman/{Models,Graph,Serialization}`.
//!
//! The [`Graph`](graph::Graph) owns its nodes and links; they refer to each other by id. Item
//! data lives in a [`DataCache`](foreskin_data::model::DataCache), which every operation that
//! has to look at it takes as an argument.

pub mod annotations;
pub mod graph;
pub mod links;
pub mod nodes;
pub mod quality;
pub mod save;
pub mod selectors;
pub mod session;
pub mod solver;
pub mod summary;

#[cfg(test)]
mod test_util;
