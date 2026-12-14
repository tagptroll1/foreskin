//! Beacon reach and power numbers of a template, computed as if the segment repeated endlessly
//! along its axis.

use foreskin_map::plan::{PlanId, PlannedEntity, is_crafter};
use thiserror::Error;

use crate::geometry::{Rect, offset};
use crate::model::{PrototypeFacts, Template};

/// Most copies on each side; keeps absurd distances from making huge lists.
const MAX_COPIES: i32 = 256;
const EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq)]
pub struct Stats {
    /// In the segment.
    pub crafters: u32,
    pub beacons: u32,
    pub poles: u32,
    /// Beacons / crafters, 0 without crafters.
    pub beacons_per_crafter: f64,
    /// Mean number of beacons (all copies) reaching each segment crafter.
    pub reach_avg: f64,
    pub reach_min: u32,
    pub reach_max: u32,
    /// Per segment crafter.
    pub reach: Vec<(PlanId, u32)>,
    /// Segment entities that need power and no pole powers.
    pub unpowered: Vec<PlanId>,
    /// With a repeat: the poles of copies 0 and 1 form one wire network. Without: those of
    /// copy 0 do. Without poles: nothing in the segment needs power.
    pub poles_connected: bool,
    /// Entities of the segment whose prototype has no facts.
    pub unknown: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum StatsError {
    #[error("Segments overlap: the period is shorter than the template")]
    Overlap,
}

/// One entity of one copy.
struct Placed<'a> {
    copy: i32,
    entity: &'a PlannedEntity,
    facts: &'a PrototypeFacts,
    rect: Rect,
}

fn area(facts: &PrototypeFacts) -> f64 {
    [
        facts.beacon_supply_distance,
        facts.pole_supply_distance,
        facts.pole_wire_distance,
    ]
    .into_iter()
    .flatten()
    .fold(0.0, f64::max)
}

/// Copies on each side that cover the longest reach.
fn copies_needed(template: &Template, period: u32) -> i32 {
    let reach = template.prototypes.values().map(area).fold(0.0, f64::max);
    let extent = f64::from(template.bounds().0.max(template.bounds().1));
    let copies = ((reach + extent) / f64::from(period.max(1))).ceil() + 1.0;
    copies.min(f64::from(MAX_COPIES)) as i32
}

impl Template {
    pub fn stats(&self) -> Result<Stats, StatsError> {
        let repeat = self.repeat;
        if repeat.is_some_and(|repeat| repeat.period == 0 || self.overlaps_next_copy(repeat)) {
            return Err(StatsError::Overlap);
        }
        let copies = repeat.map_or(0, |repeat| copies_needed(self, repeat.period));
        let mut placed = Vec::new();
        let mut unknown = 0;
        for copy in -copies..=copies {
            let (dx, dy) = repeat.map_or((0, 0), |repeat| offset(repeat, copy));
            for entity in &self.entities {
                match self.prototypes.get(&entity.name) {
                    Some(facts) => placed.push(Placed {
                        copy,
                        entity,
                        facts,
                        rect: Rect::of(entity, dx, dy),
                    }),
                    None if copy == 0 => unknown += 1,
                    None => {}
                }
            }
        }
        let segment = || placed.iter().filter(|item| item.copy == 0);
        let beacons = || placed.iter().filter(|item| item.facts.beacon_supply_distance.is_some());
        let poles = || placed.iter().filter(|item| item.facts.pole_supply_distance.is_some());

        let reach: Vec<(PlanId, u32)> = segment()
            .filter(|item| is_crafter(&item.facts.kind))
            .map(|crafter| {
                let reaching = beacons().filter(|beacon| {
                    let distance = beacon.facts.beacon_supply_distance.unwrap_or(0.0);
                    beacon.rect.grown(distance).overlaps(crafter.rect)
                });
                (crafter.entity.id, reaching.count() as u32)
            })
            .collect();

        let crafters = reach.len() as u32;
        let beacon_count = beacons().filter(|item| item.copy == 0).count() as u32;
        let pole_count = poles().filter(|item| item.copy == 0).count() as u32;
        let counts = reach.iter().map(|&(_, count)| count);
        let total: u32 = counts.clone().sum();

        let powered = |rect: Rect| {
            poles().any(|pole| {
                let (x, y) = pole.rect.center();
                let half = pole.facts.pole_supply_distance.unwrap_or(0.0);
                let square = Rect {
                    min_x: x - half,
                    min_y: y - half,
                    max_x: x + half,
                    max_y: y + half,
                };
                square.overlaps(rect)
            })
        };
        let unpowered = segment()
            .filter(|item| item.facts.electric && !powered(item.rect))
            .map(|item| item.entity.id)
            .collect();

        let network_copies = i32::from(repeat.is_some());
        let in_network = |pole: &&Placed| (0..=network_copies).contains(&pole.copy);
        let network: Vec<&Placed> = poles().filter(in_network).collect();
        let poles_connected = if network.is_empty() {
            !segment().any(|item| item.facts.electric)
        } else {
            one_network(&network)
        };

        let per_crafter = |count: u32| {
            if crafters == 0 {
                0.0
            } else {
                f64::from(count) / f64::from(crafters)
            }
        };
        Ok(Stats {
            crafters,
            beacons: beacon_count,
            poles: pole_count,
            beacons_per_crafter: per_crafter(beacon_count),
            reach_avg: per_crafter(total),
            reach_min: counts.clone().min().unwrap_or(0),
            reach_max: counts.max().unwrap_or(0),
            reach,
            unpowered,
            poles_connected,
            unknown,
        })
    }

    /// Whether any footprint of copy 0 overlaps one of copy 1.
    fn overlaps_next_copy(&self, repeat: crate::model::Repeat) -> bool {
        let (dx, dy) = offset(repeat, 1);
        let rects: Vec<Rect> = self.entities.iter().map(|entity| Rect::of(entity, 0, 0)).collect();
        let next: Vec<Rect> = self.entities.iter().map(|entity| Rect::of(entity, dx, dy)).collect();
        rects.iter().any(|a| next.iter().any(|b| a.overlaps(*b)))
    }
}

/// Whether the poles are all joined by wires: centres no further apart than the smaller wire
/// distance of the two.
fn one_network(poles: &[&Placed]) -> bool {
    let mut seen = vec![false; poles.len()];
    let mut stack = vec![0];
    seen[0] = true;
    while let Some(at) = stack.pop() {
        for other in 0..poles.len() {
            if !seen[other] && wired(poles[at], poles[other]) {
                seen[other] = true;
                stack.push(other);
            }
        }
    }
    seen.into_iter().all(|seen| seen)
}

fn wired(a: &Placed, b: &Placed) -> bool {
    let wire = |pole: &Placed| pole.facts.pole_wire_distance.unwrap_or(0.0);
    let (ax, ay) = a.rect.center();
    let (bx, by) = b.rect.center();
    (ax - bx).hypot(ay - by) <= wire(a).min(wire(b)) + EPSILON
}

#[cfg(test)]
mod tests;
