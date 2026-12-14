//! Segment templates: one repeatable piece of a production line (machines, beacons, poles) laid
//! out on the tile grid, kept as `.ftemplate` files in a library, with beacon reach and power
//! statistics computed as if the segment repeated endlessly along one axis. Pure data; no UI.
//!
//! [`model`] is what a template is, [`file`] the `.ftemplate` format, [`library`] a directory of
//! them, [`geometry`] the rectangles the numbers are computed on and [`stats`] the numbers.

pub mod file;
pub mod geometry;
pub mod library;
pub mod model;
pub mod stats;

#[cfg(test)]
mod testing;

pub use file::FileError;
pub use library::{Entry, Library, LibraryError};
pub use model::{Axis, PrototypeFacts, Repeat, Template};
pub use stats::{Stats, StatsError};
