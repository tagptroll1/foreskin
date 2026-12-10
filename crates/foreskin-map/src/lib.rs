//! The planning map: the charted world of a Factorio save as a typed, cached snapshot.
//!
//! [`load::load_map`] is the entry point. It runs the `foreskinmap` mod on the save
//! ([`reader`]) unless the [`cache`] already holds the world of the unchanged save.

pub mod cache;
pub mod geometry;
pub mod load;
pub mod reader;
pub mod snapshot;
