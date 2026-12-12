//! The planning map: the charted world of a Factorio save as a typed, cached snapshot.
//!
//! [`load::load_map`] is the entry point. It runs the `foreskinmap` mod on the save
//! ([`reader`]) unless the [`cache`] already holds the world of the unchanged save. The same
//! run exports the entity [`sprites`], cached per mod set. What the user plans on the map is a
//! [`plan`].

pub mod belts;
pub mod cache;
pub mod flow;
pub mod geometry;
pub mod inserter;
pub mod load;
pub mod plan;
pub mod reader;
pub mod snapshot;
pub mod sprites;
pub mod view;
