//! Throughput numbers on the belts: flow over capacity on every straight stretch, what each side
//! of a splitter gets, the ports that get less than they want and the supplies that back up.
//!
//! The solver is `foreskin_map::flow`; this builds its input from the plan, keeps the numbers
//! until the plan changes and draws them.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use eframe::egui::{Align2, Color32, FontId, vec2};
use foreskin_map::belts::{BeltGraph, Kind, NodeId, Side, side_of};
use foreskin_map::flow::{Demand, FlowResult, InserterReport, Supply, format_rate, inserter_flow, solve};
use foreskin_map::geometry::{Position, TilePosition};
use foreskin_map::inserter::{self, PlacedInserter, rate_text as per_second};
use foreskin_map::plan::{LinkTarget, Plan, PortKind, PortRef, Site};

use super::blocks::{GraphInfo, port_tile};
use super::{Planner, belt};
use crate::map::entities::Frame;

/// Numbers are drawn from this many screen pixels per tile.
const MIN_SCALE: f64 = 12.0;
/// Rates closer to zero than this are none.
const EPSILON: f64 = 1e-6;

const NORMAL: Color32 = Color32::WHITE;
const FULL: Color32 = Color32::from_rgb(255, 150, 40);
const SHORT: Color32 = Color32::from_rgb(255, 80, 80);
/// An inserter's maximum, outside any flow.
const IDLE: Color32 = Color32::GRAY;

#[derive(Debug, Clone)]
struct Label {
    at: Position,
    /// Pixels down from `at`.
    dy: f32,
    text: String,
    color: Color32,
}

/// The numbers of the shown surface and what they were worked out from.
pub(super) struct FlowLabels {
    /// The "Show throughput" toggle of the toolbar.
    pub(super) shown: bool,
    cache: Option<(u64, Vec<Label>)>,
}

impl Default for FlowLabels {
    fn default() -> Self {
        Self {
            shown: true,
            cache: None,
        }
    }
}

fn center(tile: TilePosition) -> Position {
    Position::new(f64::from(tile.x) + 0.5, f64::from(tile.y) + 0.5)
}

/// What the numbers depend on: the planned belts, blocks, links and port rates.
fn key(plan: &Plan, surface: &str, built: usize, info: &GraphInfo, inserters: &[PlacedInserter]) -> u64 {
    let mut hasher = DefaultHasher::new();
    belt::fingerprint(plan, surface).hash(&mut hasher);
    built.hash(&mut hasher);
    format!("{inserters:?}").hash(&mut hasher);
    format!("{:?}{:?}", plan.blocks(surface), plan.links(surface)).hash(&mut hasher);
    let mut rates: Vec<_> = info.rates.iter().collect();
    rates.sort_by_key(|(block, _)| block.0);
    for (block, list) in rates {
        block.0.hash(&mut hasher);
        for rate in list {
            rate.to_bits().hash(&mut hasher);
        }
    }
    hasher.finish()
}

/// What goes into the solver, and where the numbers of each go on the map.
#[derive(Default)]
struct Inputs {
    supplies: Vec<Supply>,
    supply_at: Vec<Position>,
    /// The block port a supply or demand is the rate of, so that inserters can take part of it.
    supply_port: Vec<Option<PortRef>>,
    demands: Vec<Demand>,
    demand_at: Vec<Position>,
    demand_port: Vec<Option<PortRef>>,
}

/// What is left of a port's rate after the inserters of its block's machines took their share.
fn left_after(served: &HashMap<PortRef, f64>, port: Option<PortRef>) -> f64 {
    let share = port.and_then(|port| served.get(&port));
    share.map_or(1.0, |share| (1.0 - share).max(0.0))
}

impl Inputs {
    /// Takes off each port's share that inserters serve instead.
    fn without_served(&mut self, served: &HashMap<PortRef, f64>) {
        for (supply, &port) in self.supplies.iter_mut().zip(&self.supply_port) {
            supply.rate *= left_after(served, port);
        }
        for (demand, &port) in self.demands.iter_mut().zip(&self.demand_port) {
            let left = left_after(served, port);
            demand.rate = demand.rate.map(|rate| rate * left);
        }
    }
}

fn inputs(graph: &BeltGraph, plan: &Plan, surface: &str, info: &GraphInfo) -> Inputs {
    let mut found = Inputs::default();
    for (id, node) in graph.nodes() {
        let Some(joined) = node.port else {
            continue;
        };
        let Some(port) = plan
            .block(surface, joined.block)
            .and_then(|block| block.port(joined.port))
        else {
            continue;
        };
        if port.flow.fluid {
            continue;
        }
        let at = port_tile(plan, surface, joined).map_or(node.piece.footprint.center(), center);
        let rate = info.rate(joined);
        match port.kind {
            PortKind::Output => {
                found.supplies.push(Supply {
                    node: id,
                    item: port.flow.name.clone(),
                    rate,
                });
                found.supply_at.push(at);
                found.supply_port.push(Some(joined));
            }
            PortKind::Input => {
                found.demands.push(Demand {
                    node: id,
                    item: port.flow.name.clone(),
                    rate: Some(rate),
                });
                found.demand_at.push(at);
                found.demand_port.push(Some(joined));
            }
        }
    }
    // Markers on a splitter tile are ignored: a splitter hands on, it does not take or give.
    let belt_at = |position| {
        graph
            .node_at(position)
            .filter(|&id| graph.node(id).is_some_and(|node| node.piece.kind != Kind::Splitter))
    };
    for link in plan.links(surface) {
        let rate = info.rate(link.from);
        match &link.to {
            LinkTarget::Sink(marker) if !marker.flow.fluid => {
                if let Some(node) = belt_at(marker.position) {
                    found.demands.push(Demand {
                        node,
                        item: marker.flow.name.clone(),
                        rate: None,
                    });
                    found.demand_at.push(center(marker.position));
                    found.demand_port.push(None);
                }
            }
            LinkTarget::Source(marker) if !marker.flow.fluid => {
                if let Some(node) = belt_at(marker.position) {
                    found.supplies.push(Supply {
                        node,
                        item: marker.flow.name.clone(),
                        rate,
                    });
                    found.supply_at.push(center(marker.position));
                    found.supply_port.push(None);
                }
            }
            _ => {}
        }
    }
    found
}

fn ratio(flow: f64, capacity: f64) -> (String, Color32) {
    let text = format!("{}/{}", format_rate(flow), format_rate(capacity));
    let color = if flow >= capacity - EPSILON { FULL } else { NORMAL };
    (text, color)
}

/// One label per straight stretch of belt, in the middle of it.
fn run_labels(graph: &BeltGraph, result: &FlowResult, short: &HashSet<NodeId>, labels: &mut Vec<Label>) {
    let mut seen = vec![false; graph.len()];
    let mut flush = |stretch: &mut Vec<NodeId>| {
        if let Some(&middle) = stretch.get(stretch.len() / 2)
            && let (Some(node), Some(flow)) = (graph.node(middle), result.node(middle))
            && flow.total() > EPSILON
        {
            let (text, mut color) = ratio(flow.total(), flow.capacity);
            if stretch.iter().any(|id| short.contains(id)) {
                color = SHORT;
            }
            labels.push(Label {
                at: node.piece.footprint.center(),
                dy: 0.0,
                text,
                color,
            });
        }
        stretch.clear();
    };
    for (id, node) in graph.nodes() {
        if seen[id.0] || node.piece.kind == Kind::Splitter {
            continue;
        }
        let mut stretch: Vec<NodeId> = Vec::new();
        for member in graph.line(id) {
            seen[member.0] = true;
            let direction = graph.node(member).map(|node| node.piece.direction);
            let last = stretch
                .last()
                .and_then(|&last| graph.node(last))
                .map(|node| node.piece.direction);
            if last.is_some() && last != direction {
                flush(&mut stretch);
            }
            stretch.push(member);
        }
        flush(&mut stretch);
    }
}

/// What each output side of every splitter carries.
fn splitter_labels(graph: &BeltGraph, result: &FlowResult, labels: &mut Vec<Label>) {
    for (id, node) in graph.nodes() {
        let Some(flow) = result.node(id).filter(|_| node.piece.kind == Kind::Splitter) else {
            continue;
        };
        for (index, side) in [(0, Side::Left), (1, Side::Right)] {
            let carried = flow.splitter_out[index];
            if carried <= EPSILON {
                continue;
            }
            let Some(tile) = node
                .piece
                .footprint
                .tiles()
                .find(|&tile| side_of(&node.piece, tile) == side)
            else {
                continue;
            };
            let (text, color) = ratio(carried, flow.capacity);
            labels.push(Label {
                at: center(tile),
                dy: 0.0,
                text,
                color,
            });
        }
    }
}

/// One label on each inserter: what it moves, or at most moves outside a flow; red when its
/// machine wants more.
fn inserter_labels(plan: &Plan, surface: &str, reports: &[InserterReport], labels: &mut Vec<Label>) {
    for report in reports {
        let Some(entity) = plan.entity(surface, report.id) else {
            continue;
        };
        let needs = report.wanted.filter(|&wanted| wanted > report.max + EPSILON);
        let (text, color) = if let Some(wanted) = needs {
            (format!("needs {}/s", per_second(wanted)), SHORT)
        } else if let Some(moved) = report.moved {
            (format!("≈{}/s", per_second(moved)), NORMAL)
        } else {
            (format!("≈{}/s", per_second(report.max)), IDLE)
        };
        labels.push(Label {
            at: entity.footprint().center(),
            dy: 0.0,
            text,
            color,
        });
    }
}

fn compute(
    graph: &BeltGraph,
    plan: &Plan,
    surface: &str,
    info: &GraphInfo,
    inserters: &[PlacedInserter],
) -> Vec<Label> {
    let mut given = inputs(graph, plan, surface, info);
    let by_inserters = inserter_flow(graph, plan, surface, inserters, &given.supplies, |port| info.rate(port));
    given.without_served(&by_inserters.served);
    let mut supplies = given.supplies.clone();
    supplies.extend(by_inserters.supplies.iter().cloned());
    let mut demands = given.demands.clone();
    demands.extend(by_inserters.demands.iter().cloned());
    let result = solve(graph, &supplies, &demands);
    let mut short = HashSet::new();
    let mut labels = Vec::new();
    let reports = by_inserters.reports(&result, given.supplies.len(), given.demands.len());
    inserter_labels(plan, surface, &reports, &mut labels);
    for ((demand, got), at) in given.demands.iter().zip(&result.demands).zip(&given.demand_at) {
        if got.unmet() > EPSILON {
            short.insert(demand.node);
            labels.push(Label {
                at: *at,
                dy: -14.0,
                text: format!(
                    "{}/{}",
                    format_rate(got.delivered),
                    format_rate(got.wanted.unwrap_or(0.0))
                ),
                color: SHORT,
            });
        }
    }
    for (got, at) in result.supplies.iter().zip(&given.supply_at) {
        if got.backed_up > EPSILON {
            labels.push(Label {
                at: *at,
                dy: 14.0,
                text: format!("+{} backed up", format_rate(got.backed_up)),
                color: FULL,
            });
        }
    }
    run_labels(graph, &result, &short, &mut labels);
    splitter_labels(graph, &result, &mut labels);
    for error in &result.errors {
        let foreskin_map::flow::FlowError::Loop { tile } = error;
        labels.push(Label {
            at: center(*tile),
            dy: -14.0,
            text: error.to_string(),
            color: SHORT,
        });
    }
    labels
}

/// Draws the numbers of the shown surface when zoomed in; they are worked out again only when
/// the plan changed.
pub(super) fn paint(planner: &mut Planner, frame: Frame<'_>, plan: &Plan, site: Site<'_>) {
    if !planner.flow.shown || frame.camera.scale < MIN_SCALE {
        return;
    }
    let Some((map, _, surface)) = site.charted() else {
        return;
    };
    let inserters = inserter::planned(plan, &surface.name, map, planner.info.hands);
    let current = key(plan, &surface.name, surface.entities.len(), &planner.info, &inserters);
    if planner.flow.cache.as_ref().is_none_or(|(have, _)| *have != current) {
        let graph = planner.belts.graph(map, surface, plan);
        let labels = compute(graph, plan, &surface.name, &planner.info, &inserters);
        planner.flow.cache = Some((current, labels));
    }
    let Some((_, labels)) = &planner.flow.cache else {
        return;
    };
    let font = FontId::proportional(12.0);
    for label in labels {
        let at = frame.camera.to_screen(frame.area, label.at) + vec2(0.0, label.dy);
        if !frame.area.contains(at) {
            continue;
        }
        let galley = frame
            .painter
            .layout_no_wrap(label.text.clone(), font.clone(), label.color);
        let rect = Align2::CENTER_CENTER.anchor_size(at, galley.size());
        frame
            .painter
            .rect_filled(rect.expand(2.0), 2.0, Color32::from_black_alpha(190));
        frame.painter.galley(rect.min, galley, label.color);
    }
}
