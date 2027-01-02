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
use foreskin_map::plan::{LinkTarget, Plan, PortKind, PortRef, Priority, Site};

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

impl FlowLabels {
    /// Drops the numbers: their key only counts the built entities of the map.
    pub(super) fn map_changed(&mut self) {
        self.cache = None;
    }

    #[cfg(test)]
    pub(super) fn cached(&self) -> bool {
        self.cache.is_some()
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
                    item: Some(port.flow.name.clone()),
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
                        item: Some(marker.flow.name.clone()),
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
        let overflow = match node.piece.output_priority {
            Priority::None => None,
            Priority::Left => Some(1),
            Priority::Right => Some(0),
        };
        for (index, side) in [(0, Side::Left), (1, Side::Right)] {
            let carried = flow.splitter_out[index];
            let is_overflow = overflow == Some(index);
            if carried <= EPSILON && !is_overflow {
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
            let (text, color) = if is_overflow {
                (format!("overflow {}/s", format_rate(carried.max(0.0))), NORMAL)
            } else {
                ratio(carried, flow.capacity)
            };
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use foreskin_map::belts::planned_pieces;
    use foreskin_map::geometry::{BoundingBox, CHUNK_SIZE, ChunkPosition};
    use foreskin_map::plan::block::{Marker, Port};
    use foreskin_map::plan::{
        BeltPort, Block, BlockId, Flow, NewEntity, PlanDirection, PlanId, PlanLink, PlanSurface, Priority, Settings,
    };
    use foreskin_map::snapshot::{Chunk, EntityPrototype, MapSnapshot, Surface, TileId, TilePrototype, TileRun};

    use super::*;
    use crate::map::plan::Tool;

    #[test]
    fn a_new_map_drops_the_numbers_but_not_what_the_user_chose() {
        let mut planner = Planner::default();
        planner.arm("splitter");
        planner.selection = vec![PlanId(1)];
        *planner.show_throughput() = false;
        planner.flow.cache = Some((0, Vec::new()));
        let tool = planner.tool.clone();

        planner.map_changed();

        assert!(!planner.flow.cached());
        assert!(!planner.flow.shown);
        assert_ne!(tool, Tool::Select);
        assert_eq!(planner.tool, tool);
        assert_eq!(planner.selection(), [PlanId(1)]);
    }

    const SURFACE: &str = "nauvis";
    /// Blue belt: 0.09375 tiles per tick.
    const BLUE: f64 = 0.093_75;

    /// Grass on the chunk 0,0 with a blue belt and a blue splitter.
    fn map() -> MapSnapshot {
        let prototypes = [("belt", "transport-belt", (1, 1)), ("splitter", "splitter", (2, 1))]
            .iter()
            .map(|&(name, kind, (tile_width, tile_height))| EntityPrototype {
                name: name.into(),
                kind: kind.into(),
                tile_width,
                tile_height,
                collision_box: BoundingBox::default(),
                map_color: None,
                belt_speed: Some(BLUE),
                inserter: None,
                max_underground_distance: None,
                beacon: None,
                pole: None,
                electric: false,
            })
            .collect();
        let tiles = vec![TilePrototype {
            name: "grass".into(),
            map_color: None,
        }];
        let chunk = Chunk {
            position: ChunkPosition::new(0, 0),
            tiles: vec![TileRun {
                tile: TileId(0),
                count: (CHUNK_SIZE * CHUNK_SIZE) as u16,
            }],
            entities: 0..0,
        };
        let surface = Surface {
            game_index: 1,
            name: SURFACE.into(),
            label: "Nauvis".into(),
            zone: None,
            chunks: vec![chunk],
            entities: Vec::new(),
        };
        MapSnapshot::new(BTreeMap::new(), vec![surface], prototypes, tiles)
    }

    /// A 45/s block output port on the belt along y 0 into an east splitter at x 3; the outputs
    /// run on along y 0 and y 1 to x 5, as the app plans them and builds the graph from the plan.
    /// `sinks` says on which of them a sink marker stands.
    fn labels_after_splitter(priority: Priority, sinks: [bool; 2]) -> Vec<Label> {
        labels_after_splitter_with(priority, sinks, 45.0, None)
    }

    /// As [`labels_after_splitter`], with the block putting out `supplied` and, when `taken` is
    /// given, an input port of the block on the end of the upper output taking that much.
    fn labels_after_splitter_with(
        priority: Priority,
        sinks: [bool; 2],
        supplied: f64,
        taken: Option<f64>,
    ) -> Vec<Label> {
        let snapshot = map();
        let site = Site {
            surface: SURFACE,
            map: Some(&snapshot),
        };
        let mut plan = Plan::default();
        let mut place = |name: &str, size, x, y, settings| {
            let entry = NewEntity {
                name: name.into(),
                size,
                position: TilePosition::new(x, y),
                direction: PlanDirection::East,
                recipe: None,
                settings,
            };
            plan.place(site, entry).unwrap()
        };
        let first = place("belt", (1, 1), 0, 0, None);
        for x in 1..3 {
            place("belt", (1, 1), x, 0, None);
        }
        let settings = Settings::Splitter {
            input_priority: Priority::None,
            output_priority: priority,
            filter: None,
        };
        place("splitter", (2, 1), 3, 0, Some(settings));
        let mut ends = Vec::new();
        for (x, y) in [(4, 0), (5, 0), (4, 1), (5, 1)] {
            ends.push(place("belt", (1, 1), x, y, None));
        }
        let mut belt_ports = vec![BeltPort {
            port: PortRef {
                block: BlockId(1),
                port: 0,
            },
            belt: first,
        }];
        if taken.is_some() {
            belt_ports.push(BeltPort {
                port: PortRef {
                    block: BlockId(1),
                    port: 1,
                },
                belt: ends[1],
            });
        }
        let graph = BeltGraph::build(planned_pieces(&snapshot, plan.entities(SURFACE)), &belt_ports);
        let port = |kind| Port {
            kind,
            flow: Flow::item("iron-plate"),
            slot: None,
        };
        let marker = |x, y| Marker {
            flow: Flow::item("iron-plate"),
            position: TilePosition::new(x, y),
        };
        let from = PortRef {
            block: BlockId(1),
            port: 0,
        };
        let links: Vec<_> = sinks
            .iter()
            .enumerate()
            .filter(|(_, on)| **on)
            .map(|(row, _)| PlanLink {
                from,
                to: LinkTarget::Sink(marker(5, row as i32)),
            })
            .collect();
        let surface: &mut PlanSurface = plan.surfaces.entry(SURFACE.into()).or_default();
        surface.blocks.push(Block {
            id: BlockId(1),
            name: "Plates".into(),
            members: Vec::new(),
            recipe: None,
            machine: None,
            graph_node: None,
            ports: vec![port(PortKind::Output), port(PortKind::Input)],
        });
        surface.links = links;
        surface.belt_ports = belt_ports.clone();
        let mut info = GraphInfo::default();
        info.rates.insert(BlockId(1), vec![supplied, taken.unwrap_or(0.0)]);
        compute(&graph, &plan, SURFACE, &info, &[])
    }

    /// The texts of the labels on the tiles of one row, left to right.
    fn row(labels: &[Label], y: f64) -> Vec<String> {
        let mut found: Vec<_> = labels
            .iter()
            .filter(|label| (label.at.y - (y + 0.5)).abs() < 1e-9)
            .collect();
        found.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
        found.iter().map(|label| label.text.clone()).collect()
    }

    #[test]
    fn a_full_belt_into_a_splitter_halves_on_each_output() {
        let labels = labels_after_splitter(Priority::None, [true, true]);
        assert_eq!(row(&labels, 0.0), ["45/45", "22.5/45", "22.5/45"], "{labels:?}");
        assert_eq!(row(&labels, 1.0), ["22.5/45", "22.5/45"], "{labels:?}");
    }

    #[test]
    fn output_priority_sends_everything_to_its_side() {
        let labels = labels_after_splitter(Priority::Left, [true, true]);
        assert_eq!(row(&labels, 0.0), ["45/45", "45/45", "45/45"], "{labels:?}");
        assert_eq!(row(&labels, 1.0), ["overflow 0/s"], "{labels:?}");
    }

    #[test]
    fn overflow_shows_what_the_priority_side_cannot_take() {
        // 15 supplied, the priority (upper) side takes 10 of it with an input port.
        let labels = labels_after_splitter_with(Priority::Left, [false, true], 15.0, Some(10.0));
        assert_eq!(row(&labels, 1.0), ["overflow 5/s", "5/45"], "{labels:?}");
        // The priority side takes all of it.
        let labels = labels_after_splitter_with(Priority::Left, [false, true], 15.0, Some(15.0));
        assert_eq!(row(&labels, 1.0)[0], "overflow 0/s", "{labels:?}");
    }

    #[test]
    fn one_connected_output_gets_it_all() {
        let labels = labels_after_splitter(Priority::None, [true, false]);
        assert_eq!(row(&labels, 0.0), ["45/45", "45/45", "45/45"], "{labels:?}");
        assert_eq!(row(&labels, 1.0), Vec::<String>::new(), "{labels:?}");
    }
}
