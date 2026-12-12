//! Belt flows: what each belt carries of each item, from what the plan supplies and demands.
//!
//! [`solve`] is behavioural, not an optimum, and deterministic:
//!
//! 1. Backwards, every node gets the amount of each item its downstream can take: the belt
//!    capacity, what its successors take, ending at demands. A splitter takes what its two
//!    outputs take, by how it routes the item.
//! 2. A splitter shares an item 50/50; a side that takes less gets what it can and the rest goes
//!    to the other. An output priority side is filled first. Assumption (the game does not
//!    document blocked filter sides): a filter is the item of the splitter, sent to its output
//!    priority side only; every other item uses the other side only; neither overflows. A
//!    filter without an output priority side does nothing.
//! 3. Forwards from the supplies, each belt carries what comes in, capped by its capacity (all
//!    items share it) and by what is taken. When a splitter takes less than comes in, the input
//!    priority side is served first, else both inputs lose in proportion.
//!
//! What cannot be placed is spread over the supplies of its item in proportion to their rates
//! as backed up. Belt loops are not solved: the component with one is left out and reported.
//! Assumption: a side-load ([`Entry::SideLoad`](crate::belts::Entry)) fills only the lane on its
//! side: at most `capacity / 2 - straight_in / 2` of the target belt (what comes straight in is
//! spread evenly over both lanes), each side its own lane; the rest backs up. A curve (side into a
//! belt with nothing behind it) fills the whole belt. Downstream of the joining tile only totals
//! are tracked. The backward pass uses the straight flow the forward pass found, and the two are
//! repeated (a few rounds at most) until that settles.
//!
//! Inserters between a belt and a block's machine are supplies and demands too, see
//! [`inserter_flow`]. A demand without an item takes up to its rate of all items together, in
//! proportion to what arrives; planned inserters off a belt into anything but a block machine are
//! such demands at their maximum.

mod inserters;
mod model;
mod route;
mod solve;

#[cfg(test)]
mod inserter_tests;
#[cfg(test)]
mod tests;

pub use inserters::{InserterFlow, InserterReport, inserter_flow};
pub use model::{Demand, DemandResult, FlowError, FlowResult, NodeFlow, Supply, SupplyResult, format_rate};
pub use solve::solve;
