//! Inserters: how fast they move items and which tiles they reach. Pure functions of the
//! prototype, the hand size and the placement.
//!
//! Assumption (also in `docs/porting.md`): the numbers are the chest to chest rate. Belt pickup
//! timing, waiting for items and the drop onto a moving belt are not modelled, so the UI shows
//! them with a "≈".

mod placed;
mod reach;
mod throughput;

#[cfg(test)]
mod tests;

pub use placed::{PlacedInserter, planned};
pub use reach::{reach, rotated};
pub use throughput::{HandSizes, MAX_HAND_SIZE, cycle_ticks, hand_size, items_per_second};
pub use throughput::{max_line, max_rate, rate_text};
