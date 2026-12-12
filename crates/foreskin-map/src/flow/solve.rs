//! The solver: what can be taken downstream, then what flows.
#![allow(clippy::needless_range_loop)]

use std::collections::BTreeSet;

use super::model::{Demand, DemandResult, FlowError, FlowResult, NodeFlow, Supply, SupplyResult};
use super::route::{Route, route};
use crate::belts::{BeltGraph, Edge, Entry, Kind, NodeId, Origin, Side};
use crate::plan::Priority;

const EPSILON: f64 = 1e-9;
/// How often the backward and forward pass are repeated at most to settle the side-load lanes.
/// Each round fixes the lane room one side-load deeper, so chains of that depth settle; beyond
/// it the last round is returned (its totals still respect every lane limit).
const SETTLE_ROUNDS: usize = 8;

fn index(side: Side) -> usize {
    match side {
        Side::Left => 0,
        Side::Right => 1,
    }
}

fn priority_side(priority: Priority) -> Option<usize> {
    match priority {
        Priority::None => None,
        Priority::Left => Some(0),
        Priority::Right => Some(1),
    }
}

fn is_planned(graph: &BeltGraph, id: NodeId) -> bool {
    graph
        .node(id)
        .is_some_and(|node| matches!(node.piece.origin, Origin::Planned(_)))
}

/// Built belts are not solved: loops among them (a sushi belt) are no concern of the solver.
fn both_planned(graph: &BeltGraph, a: NodeId, b: NodeId) -> bool {
    is_planned(graph, a) && is_planned(graph, b)
}

/// Nodes in an order where every node comes after what hands to it; the nodes left over are on
/// or behind a loop.
fn order(graph: &BeltGraph) -> (Vec<NodeId>, Vec<NodeId>) {
    let count = graph.len();
    let mut waiting = vec![0usize; count];
    for (id, _) in graph.nodes() {
        for edge in graph.successors(id) {
            if both_planned(graph, id, edge.to) {
                waiting[edge.to.0] += 1;
            }
        }
    }
    let mut queue: Vec<NodeId> = (0..count).filter(|&at| waiting[at] == 0).map(NodeId).collect();
    let mut head = 0;
    while head < queue.len() {
        let id = queue[head];
        head += 1;
        for edge in graph.successors(id) {
            if !both_planned(graph, id, edge.to) {
                continue;
            }
            waiting[edge.to.0] -= 1;
            if waiting[edge.to.0] == 0 {
                queue.push(edge.to);
            }
        }
    }
    let left = (0..count).filter(|&at| waiting[at] > 0).map(NodeId).collect();
    (queue, left)
}

/// The weakly connected component of every node, as the lowest node id in it.
fn components(graph: &BeltGraph) -> Vec<usize> {
    fn find(parent: &mut [usize], mut at: usize) -> usize {
        while parent[at] != at {
            parent[at] = parent[parent[at]];
            at = parent[at];
        }
        at
    }
    let mut parent: Vec<usize> = (0..graph.len()).collect();
    for (id, _) in graph.nodes() {
        for edge in graph.successors(id) {
            if !both_planned(graph, id, edge.to) {
                continue;
            }
            let (a, b) = (find(&mut parent, id.0), find(&mut parent, edge.to.0));
            parent[a.max(b)] = a.min(b);
        }
    }
    (0..graph.len()).map(|at| find(&mut parent, at)).collect()
}

/// A node that is on a loop, found from one that is on or behind it.
fn on_loop(graph: &BeltGraph, start: NodeId, stuck: &[bool]) -> NodeId {
    let mut seen = BTreeSet::new();
    let mut at = start;
    while seen.insert(at) {
        let before = graph
            .predecessors(at)
            .into_iter()
            .map(|(from, _)| from)
            .find(|from| stuck[from.0]);
        match before {
            Some(from) => at = from,
            None => break,
        }
    }
    at
}

struct Solver<'a> {
    graph: &'a BeltGraph,
    items: Vec<String>,
    /// Per node and item: what its downstream takes per second.
    absorb: Vec<Vec<f64>>,
    /// Per node: what its downstream takes per second of all items together.
    absorb_total: Vec<f64>,
    /// Per node: what the last forward pass found coming straight in (all items together).
    straight: Vec<f64>,
    /// Per node, the demands on it with their item; `None` is any item.
    demands_at: Vec<Vec<(usize, Option<usize>)>>,
}

impl Solver<'_> {
    fn capacity(&self, id: NodeId) -> f64 {
        self.graph.node(id).map_or(0.0, |node| node.piece.speed)
    }

    fn taken_here(&self, id: NodeId, item: usize, demands: &[Demand]) -> f64 {
        self.demands_at[id.0]
            .iter()
            .filter(|&&(_, wanted)| wanted.is_none_or(|wanted| wanted == item))
            .map(|&(at, wanted)| {
                // An any-item demand may take any one item; `absorb_total` bounds the sum.
                if wanted.is_none() {
                    f64::INFINITY
                } else {
                    demands[at].rate.unwrap_or(f64::INFINITY)
                }
            })
            .sum()
    }

    fn taken_here_total(&self, id: NodeId, demands: &[Demand]) -> f64 {
        self.demands_at[id.0]
            .iter()
            .map(|&(at, _)| demands[at].rate.unwrap_or(f64::INFINITY))
            .sum()
    }

    /// What a side-load can add to a belt: half the belt less half of what comes straight in.
    fn lane_room(&self, id: NodeId) -> f64 {
        (self.capacity(id) / 2.0 - self.straight[id.0] / 2.0).max(0.0)
    }

    /// What the edge's target takes of an item through it: a side-load fills one lane.
    fn edge_absorb(&self, edge: &Edge, item: usize) -> f64 {
        let taken = self.absorb[edge.to.0][item];
        if edge.entry == Entry::SideLoad {
            taken.min(self.lane_room(edge.to))
        } else {
            taken
        }
    }

    fn edge_absorb_total(&self, edge: &Edge) -> f64 {
        let taken = self.absorb_total[edge.to.0];
        if edge.entry == Entry::SideLoad {
            taken.min(self.lane_room(edge.to))
        } else {
            taken
        }
    }

    /// What the two outputs of a splitter can take of an item.
    fn room(&self, id: NodeId, item: usize) -> [f64; 2] {
        let cap = self.capacity(id);
        let mut room = [0.0; 2];
        for edge in self.graph.successors(id) {
            if let Some(side) = edge.output {
                room[index(side)] += self.edge_absorb(edge, item);
            }
        }
        [room[0].min(cap), room[1].min(cap)]
    }

    fn route_of(&self, id: NodeId, item: usize) -> Route {
        let Some(node) = self.graph.node(id) else {
            return Route::Balance;
        };
        let piece = &node.piece;
        let side = priority_side(piece.output_priority);
        match (&piece.filter, side) {
            (Some(filter), Some(side)) => {
                if *filter == self.items[item] {
                    Route::Only(side)
                } else {
                    Route::Only(1 - side)
                }
            }
            (_, Some(side)) => Route::Prefer(side),
            _ => Route::Balance,
        }
    }

    fn fill_absorb(&mut self, id: NodeId, demands: &[Demand]) {
        let graph = self.graph;
        let Some(node) = graph.node(id) else {
            return;
        };
        for item in 0..self.items.len() {
            let taken = if node.piece.kind == Kind::Splitter {
                let room = self.room(id, item);
                // What both sides take, by the way the item is routed.
                let all = route(f64::INFINITY, room, self.route_of(id, item));
                all[0] + all[1]
            } else {
                let after: f64 = graph
                    .successors(id)
                    .iter()
                    .map(|edge| self.edge_absorb(edge, item))
                    .sum();
                (self.taken_here(id, item, demands) + after).min(node.piece.speed)
            };
            self.absorb[id.0][item] = taken;
        }
        let after: f64 = graph
            .successors(id)
            .iter()
            .map(|edge| self.edge_absorb_total(edge))
            .sum();
        self.absorb_total[id.0] = if node.piece.kind == Kind::Splitter {
            let mut sides = [0.0; 2];
            for edge in graph.successors(id) {
                if let Some(side) = edge.output {
                    sides[index(side)] += self.edge_absorb_total(edge);
                }
            }
            let cap = node.piece.speed;
            sides[0].min(cap) + sides[1].min(cap)
        } else {
            (self.taken_here_total(id, demands) + after).min(node.piece.speed)
        };
    }
}

/// Solves the flows of a belt graph: what each belt carries of each item, what the splitters
/// hand to each side, what the demands get and what the supplies cannot put out.
pub fn solve(graph: &BeltGraph, supplies: &[Supply], demands: &[Demand]) -> FlowResult {
    // The room of a side-load depends on what comes straight in, which only the forward pass
    // knows; the passes are repeated with what it found until that settles.
    let mut straight = vec![0.0; graph.len()];
    let (mut result, mut found) = solve_once(graph, supplies, demands, &straight);
    for _ in 1..SETTLE_ROUNDS {
        let settled = found
            .iter()
            .zip(&straight)
            .all(|(new, old)| (new - old).abs() <= EPSILON);
        if settled {
            break;
        }
        straight = found;
        (result, found) = solve_once(graph, supplies, demands, &straight);
    }
    result
}

/// One backward and forward pass, with the straight flow per belt assumed for the side-load lanes;
/// gives the result and the straight flow per belt it found.
fn solve_once(graph: &BeltGraph, supplies: &[Supply], demands: &[Demand], straight: &[f64]) -> (FlowResult, Vec<f64>) {
    let count = graph.len();
    let items: Vec<String> = supplies
        .iter()
        .map(|supply| &supply.item)
        .chain(demands.iter().filter_map(|demand| demand.item.as_ref()))
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let item_of = |name: &str| items.iter().position(|item| item == name);

    let (sorted, stuck_nodes) = order(graph);
    let mut stuck = vec![false; count];
    for id in &stuck_nodes {
        stuck[id.0] = true;
    }
    let component = components(graph);
    let mut errors = Vec::new();
    let mut bad: Vec<usize> = Vec::new();
    for &id in &stuck_nodes {
        if bad.contains(&component[id.0]) {
            continue;
        }
        bad.push(component[id.0]);
        let found = on_loop(graph, id, &stuck);
        if let Some(node) = graph.node(found) {
            errors.push(FlowError::Loop {
                tile: node.piece.footprint.position,
            });
        }
    }
    let usable = |id: NodeId| !bad.contains(&component[id.0]);

    let mut demands_at = vec![Vec::new(); count];
    for (at, demand) in demands.iter().enumerate() {
        let wanted = match &demand.item {
            Some(name) => item_of(name).map(Some),
            None => Some(None),
        };
        if let (Some(list), Some(wanted)) = (demands_at.get_mut(demand.node.0), wanted) {
            list.push((at, wanted));
        }
    }
    let mut solver = Solver {
        graph,
        items: items.clone(),
        absorb: vec![vec![0.0; items.len()]; count],
        absorb_total: vec![0.0; count],
        straight: straight.to_vec(),
        demands_at,
    };

    let sorted: Vec<NodeId> = sorted.into_iter().filter(|&id| usable(id)).collect();
    // Backward: what can be taken.
    for &id in sorted.iter().rev() {
        solver.fill_absorb(id, demands);
    }

    // Forward: what flows. `inflow[node][slot][item]`, slots as in `slot_of`.
    let width = items.len();
    let mut inflow = vec![vec![0.0; width * 4]; count];
    let mut straight_found = vec![0.0; count];
    for supply in supplies {
        if let (Some(at), Some(item)) = (inflow.get_mut(supply.node.0), item_of(&supply.item))
            && usable(supply.node)
        {
            at[item] += supply.rate.max(0.0);
        }
    }
    let mut nodes = vec![NodeFlow::default(); count];
    let mut delivered = vec![0.0; demands.len()];
    // What each demand took, by item.
    let mut delivered_item = vec![vec![0.0; width]; demands.len()];
    for &id in &sorted {
        let Some(node) = graph.node(id) else {
            continue;
        };
        let cap = node.piece.speed;
        nodes[id.0].capacity = cap;
        let mut out = vec![0.0; width];
        if node.piece.kind == Kind::Splitter {
            let mut sides = [vec![0.0; width], vec![0.0; width]];
            let mut accepted = [0.0; 2];
            for item in 0..width {
                let (left, right) = (inflow[id.0][item], inflow[id.0][width + item]);
                let total = left + right;
                let room = solver.room(id, item);
                let routed = route(total, room, solver.route_of(id, item));
                sides[0][item] = routed[0];
                sides[1][item] = routed[1];
            }
            // A side carries at most its capacity of all items together.
            for side in &mut sides {
                let sum: f64 = side.iter().sum();
                if sum > cap + EPSILON {
                    side.iter_mut().for_each(|value| *value *= cap / sum);
                }
            }
            let priority = priority_side(node.piece.input_priority);
            for item in 0..width {
                let (left, right) = (inflow[id.0][item], inflow[id.0][width + item]);
                let through = sides[0][item] + sides[1][item];
                let mut taken = [0.0; 2];
                let total = left + right;
                if total <= through + EPSILON {
                    taken = [left, right];
                } else if let Some(first) = priority {
                    let wants = [left, right];
                    taken[first] = wants[first].min(through);
                    taken[1 - first] = (through - taken[first]).min(wants[1 - first]);
                } else if total > 0.0 {
                    taken = [through * left / total, through * right / total];
                }
                accepted[0] += taken[0];
                accepted[1] += taken[1];
            }
            let flow = &mut nodes[id.0];
            flow.splitter_in = accepted;
            flow.splitter_out = [sides[0].iter().sum(), sides[1].iter().sum()];
            for item in 0..width {
                let through = sides[0][item] + sides[1][item];
                if through > EPSILON {
                    flow.items.insert(items[item].clone(), through);
                }
            }
            for edge in graph.successors(id) {
                let Some(side) = edge.output else {
                    continue;
                };
                for item in 0..width {
                    push(
                        &mut inflow,
                        slot_of(graph, id, edge),
                        edge.to,
                        item,
                        width,
                        sides[index(side)][item],
                    );
                }
            }
            continue;
        }

        // A side-load fills one lane: half the belt minus half of what comes straight in.
        let straight: f64 = inflow[id.0][..width].iter().sum::<f64>().min(cap);
        straight_found[id.0] = straight;
        let room = (cap / 2.0 - straight / 2.0).max(0.0);
        for lane in 2..4 {
            let slots = lane * width..(lane + 1) * width;
            let sum: f64 = inflow[id.0][slots.clone()].iter().sum();
            let scale = if sum > EPSILON { (room / sum).min(1.0) } else { 0.0 };
            for item in 0..width {
                let value = inflow[id.0][lane * width + item] * scale;
                inflow[id.0][item] += value;
            }
        }
        let mut carried: Vec<f64> = (0..width)
            .map(|item| inflow[id.0][item].min(solver.absorb[id.0][item]).max(0.0))
            .collect();
        // All items together carry at most what the belt and what is downstream take.
        let sum: f64 = carried.iter().sum();
        let limit = cap.min(solver.absorb_total[id.0]);
        if sum > limit + EPSILON {
            carried.iter_mut().for_each(|value| *value *= limit / sum);
        }
        // Limited demands take their share first (those for an item before those for any item);
        // an unlimited one (a sink) only gets what is left, whatever the order the demands were
        // given in.
        let mut here = solver.demands_at[id.0].clone();
        here.sort_by_key(|&(at, item)| (demands[at].rate.is_none(), item.is_none()));
        for (at, item) in here {
            let rate = demands[at].rate.unwrap_or(f64::INFINITY);
            if let Some(item) = item {
                // What one demand takes the next does not get.
                let remaining = (carried[item] + out[item]).max(0.0);
                let take = remaining.min(rate);
                delivered[at] = take;
                delivered_item[at][item] = take;
                out[item] -= take;
            } else {
                // Any item: in proportion to what is left of each.
                let mut left = vec![0.0; width];
                for item in 0..width {
                    left[item] = (carried[item] + out[item]).max(0.0);
                }
                let remaining: f64 = left.iter().sum();
                let take = remaining.min(rate);
                delivered[at] = take;
                if remaining > 0.0 {
                    for item in 0..width {
                        let part = take * left[item] / remaining;
                        delivered_item[at][item] = part;
                        out[item] -= part;
                    }
                }
            }
        }
        for item in 0..width {
            if carried[item] > EPSILON {
                nodes[id.0].items.insert(items[item].clone(), carried[item]);
            }
            let left = (carried[item] + out[item]).max(0.0);
            if let Some(edge) = graph.successors(id).first() {
                push(&mut inflow, slot_of(graph, id, edge), edge.to, item, width, left);
            }
        }
    }
    let found = straight_found;

    let mut supplies_result: Vec<SupplyResult> = supplies
        .iter()
        .map(|supply| SupplyResult {
            offered: supply.rate.max(0.0),
            backed_up: 0.0,
        })
        .collect();
    // Per belt network (connected component) and item: what is lost is shared by the supplies.
    let part = |node: NodeId| component.get(node.0).copied();
    for (name_at, name) in items.iter().enumerate() {
        let mut networks: Vec<usize> = supplies
            .iter()
            .filter(|supply| supply.item == *name && usable(supply.node))
            .filter_map(|supply| part(supply.node))
            .collect();
        networks.sort_unstable();
        networks.dedup();
        for network in networks {
            let here = |node: NodeId| part(node) == Some(network);
            let offered: f64 = supplies
                .iter()
                .filter(|supply| supply.item == *name && here(supply.node))
                .map(|supply| supply.rate.max(0.0))
                .sum();
            let got: f64 = demands
                .iter()
                .enumerate()
                .filter(|(_, demand)| here(demand.node))
                .map(|(at, _)| delivered_item[at][name_at])
                .sum();
            let lost = (offered - got).max(0.0);
            if lost <= EPSILON || offered <= 0.0 {
                continue;
            }
            for (at, supply) in supplies.iter().enumerate() {
                if supply.item == *name && here(supply.node) {
                    supplies_result[at].backed_up = lost * supply.rate.max(0.0) / offered;
                }
            }
        }
    }
    let demands_result = demands
        .iter()
        .enumerate()
        .map(|(at, demand)| DemandResult {
            wanted: demand.rate,
            delivered: delivered[at],
        })
        .collect();
    let result = FlowResult {
        nodes,
        supplies: supplies_result,
        demands: demands_result,
        errors,
    };
    (result, found)
}

/// The slot of a node's inflow an edge adds to: 0 and 1 are the input sides of a splitter (belts
/// use 0 for what comes straight in), 2 and 3 the two side-load lanes of a belt.
fn slot_of(graph: &BeltGraph, from: NodeId, edge: &Edge) -> usize {
    match edge.entry {
        Entry::Splitter(side) => index(side),
        Entry::SideLoad => {
            let turned = match (graph.node(from), graph.node(edge.to)) {
                (Some(from), Some(to)) => from.piece.direction == to.piece.direction.turned(),
                _ => true,
            };
            if turned { 2 } else { 3 }
        }
        _ => 0,
    }
}

/// Adds flow to what a node takes in on a slot.
fn push(inflow: &mut [Vec<f64>], slot: usize, to: NodeId, item: usize, width: usize, amount: f64) {
    inflow[to.0][slot * width + item] += amount;
}
