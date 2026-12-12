//! Belt tiers: the transport belt prototypes of a map, and the underground belt and splitter of
//! the same speed.

use super::piece::{ITEMS_PER_SPEED, tier_of};
use crate::snapshot::{EntityPrototype, MapSnapshot};

/// The transport belt prototypes, slowest first.
pub fn belt_tiers(map: &MapSnapshot) -> Vec<&EntityPrototype> {
    let is_belt = |prototype: &&EntityPrototype| prototype.kind == "transport-belt" && prototype.belt_speed.is_some();
    let mut belts: Vec<&EntityPrototype> = map.prototypes().iter().filter(is_belt).collect();
    belts.sort_by_key(|prototype| tier_of(prototype.belt_speed.unwrap_or(0.0)));
    belts
}

/// Items per second a belt of this prototype carries on both lanes.
pub fn items_per_second(prototype: &EntityPrototype) -> Option<f64> {
    prototype.belt_speed.map(|speed| speed * ITEMS_PER_SPEED)
}

/// The prototype of type `kind` (`underground-belt`, `splitter`) with the speed of the named
/// belt.
pub fn sibling<'a>(map: &'a MapSnapshot, belt: &str, kind: &str) -> Option<&'a EntityPrototype> {
    let speed = map.prototype(map.prototype_id(belt)?)?.belt_speed?;
    let tier = tier_of(speed);
    let same = |prototype: &&EntityPrototype| {
        prototype.kind == kind && prototype.belt_speed.is_some_and(|other| tier_of(other) == tier)
    };
    map.prototypes().iter().find(same)
}

/// `Transport belt (15/s)`.
pub fn label(display: &str, prototype: &EntityPrototype) -> String {
    match items_per_second(prototype) {
        Some(rate) => format!("{display} ({rate}/s)"),
        None => display.to_string(),
    }
}
