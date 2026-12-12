//! Inserters in the flow: an inserter between a belt and a machine of a block takes the item off
//! the belt for the machine, or puts what the machine makes on it.
//!
//! Assumptions: an inserter wants what its machine needs of the item, the block's port rate over
//! the member count, shared by the inserters of that machine, never more than its own maximum.
//! When a recipe has several ingredients on the belt, it takes them in the recipe's ratio. An
//! inserter that picks up from a planned belt and does not drop into a machine of a block (a
//! chest, the ground, a built entity) takes its maximum off the belt, of all items in proportion
//! to what arrives. Any other inserter (machine to machine) only has its maximum.

use std::collections::{HashMap, HashSet};

use super::model::{Demand, FlowResult, Supply};
use crate::belts::{BeltGraph, Kind, NodeId};
use crate::geometry::TilePosition;
use crate::inserter::PlacedInserter;
use crate::plan::{Block, Plan, PlanId, PortKind, PortRef};

/// What the flow says of one planned inserter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InserterReport {
    pub id: PlanId,
    /// What it can move, per second.
    pub max: f64,
    /// What its machine would have it move; `None` when it is not part of a flow.
    pub wanted: Option<f64>,
    /// What it moves; `None` when it is not part of a flow.
    pub moved: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
struct Use {
    id: PlanId,
    max: f64,
    wanted: Option<f64>,
    /// Indices into the supplies and demands of the [`InserterFlow`].
    supplies: Vec<usize>,
    demands: Vec<usize>,
}

/// The supplies and demands of the inserters of a surface, to be solved together with the rest.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InserterFlow {
    pub supplies: Vec<Supply>,
    pub demands: Vec<Demand>,
    /// By port: the share of its rate (0 to 1) the inserters of the block's members take over;
    /// the port itself only gets the rest.
    pub served: HashMap<PortRef, f64>,
    uses: Vec<Use>,
}

/// An inserter between a belt and a machine.
#[derive(Debug, Clone, Copy)]
struct Job {
    /// The belt.
    node: NodeId,
    /// `Input`: belt to machine. `Output`: machine to belt.
    kind: PortKind,
    /// Index of the block in the surface.
    block: usize,
    member: PlanId,
}

/// Which machine stands where, as the index of its block and the member.
fn machine_tiles(plan: &Plan, surface: &str) -> HashMap<TilePosition, (usize, PlanId)> {
    let mut tiles = HashMap::new();
    for (index, block) in plan.blocks(surface).iter().enumerate() {
        for &member in &block.members {
            if let Some(entity) = plan.entity(surface, member) {
                tiles.extend(entity.footprint().tiles().map(|tile| (tile, (index, member))));
            }
        }
    }
    tiles
}

/// The item ports of one kind of a block, with what one machine of the block does of each.
fn machine_items(block: &Block, kind: PortKind, port_rate: &impl Fn(PortRef) -> f64) -> Vec<(PortRef, String, f64)> {
    let count = block.members.len().max(1) as f64;
    let ports = block.ports.iter().enumerate();
    ports
        .filter(|(_, port)| port.kind == kind && !port.flow.fluid)
        .map(|(index, port)| {
            let at = PortRef {
                block: block.id,
                port: index as u32,
            };
            (at, port.flow.name.clone(), port_rate(at) / count)
        })
        .collect()
}

/// Works out what the inserters of the plan take and give. `supplied` are the supplies already
/// on the belts, to tell which ingredients a belt carries; `port_rate` is the whole block's rate
/// of a port.
pub fn inserter_flow(
    graph: &BeltGraph,
    plan: &Plan,
    surface: &str,
    inserters: &[PlacedInserter],
    supplied: &[Supply],
    port_rate: impl Fn(PortRef) -> f64,
) -> InserterFlow {
    let machines = machine_tiles(plan, surface);
    let blocks = plan.blocks(surface);
    let mut on_belts: HashSet<&str> = HashSet::new();
    on_belts.extend(supplied.iter().map(|supply| supply.item.as_str()));
    let belt_at = |tile| {
        let node = graph.node_at(tile)?;
        (graph.node(node)?.piece.kind != Kind::Splitter).then_some(node)
    };
    // What each inserter does, and how many do it for the same machine.
    let mut jobs: Vec<(PlacedInserter, Option<Job>)> = Vec::new();
    let mut sharing: HashMap<(PortKind, PlanId), u32> = HashMap::new();
    for inserter in inserters {
        let feeds = belt_at(inserter.pickup).zip(machines.get(&inserter.drop));
        let takes = machines.get(&inserter.pickup).zip(belt_at(inserter.drop));
        let job = match (feeds, takes) {
            (Some((node, &(block, member))), _) => Some(Job {
                node,
                kind: PortKind::Input,
                block,
                member,
            }),
            (None, Some((&(block, member), node))) => Some(Job {
                node,
                kind: PortKind::Output,
                block,
                member,
            }),
            (None, None) => None,
        };
        if let Some(job) = job {
            *sharing.entry((job.kind, job.member)).or_default() += 1;
        }
        jobs.push((*inserter, job));
    }

    let mut found = InserterFlow::default();
    let mut counted: HashSet<(PortRef, PlanId)> = HashSet::new();
    for (inserter, job) in jobs {
        let mut used = Use {
            id: inserter.id,
            max: inserter.max,
            wanted: None,
            supplies: Vec::new(),
            demands: Vec::new(),
        };
        if job.is_none()
            && let Some(node) = belt_at(inserter.pickup)
        {
            // Off a belt into a chest, the ground or a machine outside the blocks: it takes what
            // it can of whatever the belt carries.
            used.demands.push(found.demands.len());
            found.demands.push(Demand {
                node,
                item: None,
                rate: Some(inserter.max),
            });
        }
        if let Some(job) = job
            && let Some(block) = blocks.get(job.block)
        {
            let mut items = machine_items(block, job.kind, &port_rate);
            if job.kind == PortKind::Input {
                // Only what the belts carry counts, unless nothing of the recipe is on them.
                let carried = |item: &str| on_belts.contains(item);
                if items.iter().any(|(_, item, _)| carried(item)) {
                    items.retain(|(_, item, _)| carried(item));
                }
            }
            let share = f64::from(sharing[&(job.kind, job.member)]);
            let total: f64 = items.iter().map(|(_, _, rate)| rate / share).sum();
            if total > 0.0 {
                let factor = (inserter.max / total).min(1.0);
                used.wanted = Some(total);
                let members = block.members.len().max(1) as f64;
                for (port, item, rate) in items {
                    let rate = rate / share * factor;
                    let node = job.node;
                    match job.kind {
                        PortKind::Input => {
                            used.demands.push(found.demands.len());
                            found.demands.push(Demand {
                                node,
                                item: Some(item),
                                rate: Some(rate),
                            });
                        }
                        PortKind::Output => {
                            used.supplies.push(found.supplies.len());
                            found.supplies.push(Supply { node, item, rate });
                        }
                    }
                    if counted.insert((port, job.member)) {
                        *found.served.entry(port).or_default() += 1.0 / members;
                    }
                }
            }
        }
        found.uses.push(used);
    }
    found
}

impl InserterFlow {
    /// What each inserter moved after solving. The supplies and demands of this flow came after
    /// `supply_offset` and `demand_offset` others in the lists that were solved.
    pub fn reports(&self, result: &FlowResult, supply_offset: usize, demand_offset: usize) -> Vec<InserterReport> {
        let mut reports = Vec::new();
        for used in &self.uses {
            let taken: f64 = used
                .demands
                .iter()
                .filter_map(|&at| result.demands.get(demand_offset + at))
                .map(|got| got.delivered)
                .sum();
            let given: f64 = used
                .supplies
                .iter()
                .filter_map(|&at| result.supplies.get(supply_offset + at))
                .map(|got| (got.offered - got.backed_up).max(0.0))
                .sum();
            let in_flow = !used.demands.is_empty() || !used.supplies.is_empty();
            reports.push(InserterReport {
                id: used.id,
                max: used.max,
                wanted: used.wanted,
                moved: in_flow.then_some(taken + given),
            });
        }
        reports
    }
}
