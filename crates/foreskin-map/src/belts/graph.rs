//! The belt graph: belts, undergrounds and splitters as nodes, what each hands its items to as
//! edges. Pure; throughput is computed from it elsewhere.
//!
//! - A belt or an underground output hands to the tile it points at when the thing there
//!   accepts from that side: a belt or an underground entrance from behind ([`Entry::Straight`]),
//!   a belt from the side as a turn ([`Entry::Curve`]) or as [`Entry::SideLoad`], an underground
//!   from the side as a side-load, a splitter from behind ([`Entry::Splitter`]).
//! - An underground input is joined to the nearest output of its tier in front of it within its
//!   range ([`Entry::Tunnel`]). An input of the same tier in between blocks it.
//! - A splitter has up to two inputs (the belts that point at its two tiles) and two outputs;
//!   an edge out of a splitter says on which [`Side`] it leaves.

use std::collections::HashMap;

use super::path::stepped;
use super::piece::{Kind, Origin, Piece};
use crate::geometry::TilePosition;
use crate::plan::{BeltPort, PlanDirection, PortRef, UndergroundKind};

/// Index into the graph's nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub usize);

/// Left or right of the way a splitter faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
}

/// How an edge enters what it leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// From behind, in line.
    Straight,
    /// From the side into a belt that has nothing behind it: the line turns.
    Curve,
    /// From the side into a belt that is fed from behind or from both sides, or into an
    /// underground: a lane of its own.
    SideLoad,
    /// Through the ground, from an underground input to its output.
    Tunnel,
    /// Into this input side of a splitter.
    Splitter(Side),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edge {
    pub to: NodeId,
    pub entry: Entry,
    /// The output side of a splitter this leaves by.
    pub output: Option<Side>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub piece: Piece,
    /// The port of a block this belt leaves or enters.
    pub port: Option<PortRef>,
    pub next: Vec<Edge>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BeltGraph {
    nodes: Vec<Node>,
    previous: Vec<Vec<NodeId>>,
    by_tile: HashMap<TilePosition, NodeId>,
    by_origin: HashMap<Origin, NodeId>,
}

/// The side of a splitter a tile of it is on.
pub fn side_of(splitter: &Piece, tile: TilePosition) -> Side {
    let at = splitter.footprint.position;
    let (width, height) = (splitter.footprint.width as i32, splitter.footprint.height as i32);
    let left = match splitter.direction {
        PlanDirection::North => tile.x == at.x,
        PlanDirection::East => tile.y == at.y,
        PlanDirection::South => tile.x == at.x + width - 1,
        PlanDirection::West => tile.y == at.y + height - 1,
    };
    if left { Side::Left } else { Side::Right }
}

impl BeltGraph {
    pub fn build(pieces: Vec<Piece>, ports: &[BeltPort]) -> Self {
        let mut graph = Self::default();
        for piece in pieces {
            let id = NodeId(graph.nodes.len());
            for tile in piece.footprint.tiles() {
                graph.by_tile.entry(tile).or_insert(id);
            }
            graph.by_origin.insert(piece.origin, id);
            graph.nodes.push(Node {
                piece,
                port: None,
                next: Vec::new(),
            });
        }
        for joined in ports {
            if let Some(&id) = graph.by_origin.get(&Origin::Planned(joined.belt)) {
                graph.nodes[id.0].port = Some(joined.port);
            }
        }
        let edges: Vec<Vec<Edge>> = (0..graph.nodes.len()).map(|at| graph.edges_of(NodeId(at))).collect();
        graph.previous = vec![Vec::new(); graph.nodes.len()];
        for (from, out) in edges.iter().enumerate() {
            for edge in out {
                graph.previous[edge.to.0].push(NodeId(from));
            }
        }
        for (node, out) in graph.nodes.iter_mut().zip(edges) {
            node.next = out;
        }
        graph
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.nodes.get(id.0)
    }

    pub fn nodes(&self) -> impl Iterator<Item = (NodeId, &Node)> {
        self.nodes.iter().enumerate().map(|(at, node)| (NodeId(at), node))
    }

    /// The node on a tile.
    pub fn node_at(&self, tile: TilePosition) -> Option<NodeId> {
        self.by_tile.get(&tile).copied()
    }

    pub fn node_of(&self, origin: Origin) -> Option<NodeId> {
        self.by_origin.get(&origin).copied()
    }

    /// What the node hands its items to.
    pub fn successors(&self, id: NodeId) -> &[Edge] {
        self.nodes.get(id.0).map_or(&[], |node| node.next.as_slice())
    }

    /// What hands to the node, with the edge it does it by.
    pub fn predecessors(&self, id: NodeId) -> Vec<(NodeId, Edge)> {
        let from = self.previous.get(id.0).map_or(&[][..], Vec::as_slice);
        let mut found = Vec::new();
        for &before in from {
            for edge in self.successors(before) {
                if edge.to == id {
                    found.push((before, *edge));
                }
            }
        }
        found
    }

    fn piece(&self, id: NodeId) -> &Piece {
        &self.nodes[id.0].piece
    }

    /// The edges out of a node, from the pieces alone.
    fn edges_of(&self, id: NodeId) -> Vec<Edge> {
        let piece = self.piece(id);
        match piece.kind {
            Kind::Underground(UndergroundKind::Input) => self.tunnel_of(id).into_iter().collect(),
            Kind::Belt | Kind::Underground(UndergroundKind::Output) => {
                let ahead = stepped(piece.footprint.position, piece.direction, 1);
                self.hand_over(piece, ahead, None).into_iter().collect()
            }
            Kind::Splitter => {
                let mut edges: Vec<Edge> = Vec::new();
                for tile in piece.footprint.tiles() {
                    let ahead = stepped(tile, piece.direction, 1);
                    let side = side_of(piece, tile);
                    edges.extend(self.hand_over(piece, ahead, Some(side)));
                }
                edges
            }
        }
    }

    /// The underground input's pairing: the nearest output of its tier in front, in range.
    fn tunnel_of(&self, id: NodeId) -> Option<Edge> {
        let input = self.piece(id);
        let start = input.footprint.position;
        for distance in 1..=input.max_distance {
            let tile = stepped(start, input.direction, i32::try_from(distance).unwrap_or(i32::MAX));
            let Some(found) = self.node_at(tile) else {
                continue;
            };
            let other = self.piece(found);
            let Kind::Underground(kind) = other.kind else {
                continue;
            };
            if other.tier != input.tier || other.direction != input.direction {
                continue;
            }
            match kind {
                UndergroundKind::Output => {
                    return Some(Edge {
                        to: found,
                        entry: Entry::Tunnel,
                        output: None,
                    });
                }
                UndergroundKind::Input => return None,
            }
        }
        None
    }

    /// The edge from a piece that carries to `ahead`, if what stands there takes it. `output`
    /// is the side of the splitter it leaves from.
    fn hand_over(&self, from: &Piece, ahead: TilePosition, output: Option<Side>) -> Option<Edge> {
        let to = self.node_at(ahead)?;
        let target = self.piece(to);
        let entry = match target.kind {
            Kind::Splitter => {
                if target.direction != from.direction {
                    return None;
                }
                Entry::Splitter(side_of(target, ahead))
            }
            Kind::Belt => {
                if target.direction == from.direction {
                    Entry::Straight
                } else if target.direction == from.direction.opposite() {
                    return None;
                } else if self.has_other_feed(to, from) {
                    Entry::SideLoad
                } else {
                    Entry::Curve
                }
            }
            Kind::Underground(kind) => {
                if target.direction == from.direction {
                    match kind {
                        UndergroundKind::Input => Entry::Straight,
                        // The back of an exit is the ground.
                        UndergroundKind::Output => return None,
                    }
                } else if target.direction == from.direction.opposite() {
                    return None;
                } else {
                    Entry::SideLoad
                }
            }
        };
        Some(Edge { to, entry, output })
    }

    /// Whether a belt that a perpendicular piece `side` hands to is fed otherwise too: from
    /// behind or from its other side. Then the side one is a side-load, else the line turns.
    fn has_other_feed(&self, belt: NodeId, side: &Piece) -> bool {
        let target = self.piece(belt);
        let at = target.footprint.position;
        let behind = stepped(at, target.direction.opposite(), 1);
        let mut candidates = vec![behind];
        // Both sides of the belt; the one `side` stands on is not another feed.
        for turned in [target.direction.turned(), target.direction.turned().opposite()] {
            candidates.push(stepped(at, turned, 1));
        }
        candidates.into_iter().any(|tile| {
            let Some(found) = self.node_at(tile) else {
                return false;
            };
            let other = self.piece(found);
            if other.origin == side.origin {
                return false;
            }
            self.carries_to(other, at)
        })
    }

    /// Whether `piece` carries to `tile`: it points at it and hands over to what is there.
    fn carries_to(&self, piece: &Piece, tile: TilePosition) -> bool {
        match piece.kind {
            Kind::Underground(UndergroundKind::Input) => false,
            Kind::Belt | Kind::Underground(UndergroundKind::Output) | Kind::Splitter => piece
                .footprint
                .tiles()
                .any(|own| stepped(own, piece.direction, 1) == tile),
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::belts::piece::ITEMS_PER_SPEED;
    use crate::plan::{Footprint, PlanId, Priority};

    pub(crate) fn piece(id: u32, kind: Kind, tile: (i32, i32), direction: PlanDirection) -> Piece {
        let size = if kind == Kind::Splitter { (2, 1) } else { (1, 1) };
        Piece {
            origin: Origin::Planned(PlanId(id)),
            kind,
            footprint: Footprint::new(TilePosition::new(tile.0, tile.1), size, direction),
            direction,
            tier: 31250,
            speed: 0.03125 * ITEMS_PER_SPEED,
            max_distance: 5,
            input_priority: Priority::None,
            output_priority: Priority::None,
            filter: None,
        }
    }

    pub(crate) fn belt(id: u32, x: i32, y: i32, direction: PlanDirection) -> Piece {
        piece(id, Kind::Belt, (x, y), direction)
    }

    fn graph(pieces: Vec<Piece>) -> BeltGraph {
        BeltGraph::build(pieces, &[])
    }

    fn id_of(graph: &BeltGraph, id: u32) -> NodeId {
        graph.node_of(Origin::Planned(PlanId(id))).unwrap()
    }

    #[test]
    fn straight_and_curve() {
        use PlanDirection::{East, South};
        let graph = graph(vec![
            belt(1, 0, 0, East),
            belt(2, 1, 0, East),
            belt(3, 2, 0, South),
            belt(4, 2, 1, South),
        ]);
        let next = |id| graph.successors(id_of(&graph, id)).to_vec();
        assert_eq!(next(1)[0].entry, Entry::Straight);
        assert_eq!(next(1)[0].to, id_of(&graph, 2));
        // The belt at 1,0 points east into 2,0, which points south: a turn.
        assert_eq!(next(2)[0].entry, Entry::Curve);
        assert_eq!(next(3)[0].entry, Entry::Straight);
        assert!(next(4).is_empty());
        let speed = graph.node(id_of(&graph, 1)).map(|node| node.piece.speed);
        assert_eq!(speed, Some(15.0));
    }

    #[test]
    fn side_load_when_the_target_has_a_feed_behind() {
        use PlanDirection::{East, North, South};
        // A line along y = 1 going east, and a belt from the north into 1,1.
        let graph = graph(vec![belt(1, 0, 1, East), belt(2, 1, 1, East), belt(3, 1, 0, South)]);
        let side = graph.successors(id_of(&graph, 3));
        assert_eq!(side.len(), 1);
        assert_eq!(side[0].entry, Entry::SideLoad);
        assert_eq!(graph.successors(id_of(&graph, 1))[0].entry, Entry::Straight);
        // Two sides feeding a belt with nothing behind it are both side-loads.
        let both = self::graph(vec![belt(1, 1, 0, South), belt(2, 1, 2, North), belt(3, 1, 1, East)]);
        assert_eq!(both.successors(id_of(&both, 1))[0].entry, Entry::SideLoad);
        assert_eq!(both.successors(id_of(&both, 2))[0].entry, Entry::SideLoad);
    }

    #[test]
    fn a_belt_facing_a_belt_hands_to_nothing() {
        use PlanDirection::{East, West};
        let graph = graph(vec![belt(1, 0, 0, East), belt(2, 1, 0, West)]);
        assert!(graph.successors(id_of(&graph, 1)).is_empty());
        assert!(graph.successors(id_of(&graph, 2)).is_empty());
    }

    #[test]
    fn splitter_inputs_and_outputs() {
        use PlanDirection::North;
        // A splitter facing north on 0..2 by 5; belts below it feed both sides and belts above
        // take the outputs.
        let splitter = piece(10, Kind::Splitter, (0, 5), North);
        let graph = graph(vec![
            belt(1, 0, 6, North),
            belt(2, 1, 6, North),
            splitter,
            belt(3, 0, 4, North),
            belt(4, 1, 4, North),
        ]);
        let into_left = graph.successors(id_of(&graph, 1))[0];
        let into_right = graph.successors(id_of(&graph, 2))[0];
        assert_eq!(into_left.entry, Entry::Splitter(Side::Left));
        assert_eq!(into_right.entry, Entry::Splitter(Side::Right));
        assert_eq!(into_left.to, id_of(&graph, 10));
        let out = graph.successors(id_of(&graph, 10));
        assert_eq!(out.len(), 2);
        let leaves = |side, to| out.iter().any(|edge| edge.output == Some(side) && edge.to == to);
        assert!(leaves(Side::Left, id_of(&graph, 3)));
        assert!(leaves(Side::Right, id_of(&graph, 4)));
        assert_eq!(graph.predecessors(id_of(&graph, 10)).len(), 2);
    }

    #[test]
    fn splitter_sides_follow_the_facing() {
        use PlanDirection::{East, South, West};
        let left_of = |direction, tile: (i32, i32)| {
            let splitter = piece(1, Kind::Splitter, (0, 0), direction);
            side_of(&splitter, TilePosition::new(tile.0, tile.1))
        };
        // Facing east a splitter covers 0,0 and 0,1; north is on its left.
        assert_eq!(left_of(East, (0, 0)), Side::Left);
        assert_eq!(left_of(East, (0, 1)), Side::Right);
        assert_eq!(left_of(South, (1, 0)), Side::Left);
        assert_eq!(left_of(South, (0, 0)), Side::Right);
        assert_eq!(left_of(West, (0, 1)), Side::Left);
        assert_eq!(left_of(West, (0, 0)), Side::Right);
    }

    #[test]
    fn belts_do_not_enter_a_splitter_from_the_side() {
        use PlanDirection::{East, North};
        let splitter = piece(10, Kind::Splitter, (0, 0), North);
        let graph = graph(vec![splitter.clone(), belt(1, -1, 0, East)]);
        assert!(graph.successors(id_of(&graph, 1)).is_empty());
        let behind = self::graph(vec![splitter, belt(1, 0, 1, North)]);
        assert_eq!(behind.successors(id_of(&behind, 1)).len(), 1);
    }

    fn underground(id: u32, kind: UndergroundKind, x: i32, tier: u64) -> Piece {
        let mut made = piece(id, Kind::Underground(kind), (x, 0), PlanDirection::East);
        made.tier = tier;
        made
    }

    #[test]
    fn underground_pairs_within_range_only() {
        use UndergroundKind::{Input, Output};
        let tunnel = |graph: &BeltGraph, id| {
            graph
                .successors(id_of(graph, id))
                .iter()
                .find(|edge| edge.entry == Entry::Tunnel)
                .map(|edge| edge.to)
        };
        // Max distance 5: an output five tiles on is reached, six is not.
        let near = graph(vec![underground(1, Input, 0, 1), underground(2, Output, 5, 1)]);
        assert_eq!(tunnel(&near, 1), Some(id_of(&near, 2)));
        let far = graph(vec![underground(1, Input, 0, 1), underground(2, Output, 6, 1)]);
        assert_eq!(tunnel(&far, 1), None);
    }

    #[test]
    fn underground_nearest_output_wins_and_other_tiers_are_ignored() {
        use UndergroundKind::{Input, Output};
        let tunnel = |graph: &BeltGraph| {
            graph
                .successors(id_of(graph, 1))
                .iter()
                .find(|edge| edge.entry == Entry::Tunnel)
                .map(|edge| edge.to)
        };
        let two = graph(vec![
            underground(1, Input, 0, 1),
            underground(3, Output, 4, 1),
            underground(2, Output, 2, 1),
        ]);
        assert_eq!(tunnel(&two), Some(id_of(&two, 2)));
        // A nearer output of another tier does not count.
        let other = graph(vec![
            underground(1, Input, 0, 1),
            underground(2, Output, 2, 2),
            underground(3, Output, 4, 1),
        ]);
        assert_eq!(tunnel(&other), Some(id_of(&other, 3)));
        let alone = graph(vec![underground(1, Input, 0, 1), underground(2, Output, 2, 2)]);
        assert_eq!(tunnel(&alone), None);
        // An input of the tier in between takes the output.
        let blocked = graph(vec![
            underground(1, Input, 0, 1),
            underground(2, Input, 2, 1),
            underground(3, Output, 4, 1),
        ]);
        assert_eq!(tunnel(&blocked), None);
    }

    #[test]
    fn underground_ends_take_belts_and_hand_on() {
        use PlanDirection::East;
        use UndergroundKind::{Input, Output};
        let graph = graph(vec![
            belt(1, -1, 0, East),
            underground(2, Input, 0, 31250),
            underground(3, Output, 3, 31250),
            belt(4, 4, 0, East),
        ]);
        assert_eq!(graph.successors(id_of(&graph, 1))[0].entry, Entry::Straight);
        assert_eq!(graph.successors(id_of(&graph, 2))[0].entry, Entry::Tunnel);
        assert_eq!(graph.successors(id_of(&graph, 3))[0].to, id_of(&graph, 4));
    }

    #[test]
    fn ports_are_recorded_on_the_belt() {
        use crate::plan::BlockId;
        let port = PortRef {
            block: BlockId(1),
            port: 0,
        };
        let graph = BeltGraph::build(
            vec![belt(7, 0, 0, PlanDirection::East)],
            &[BeltPort { port, belt: PlanId(7) }],
        );
        let found = graph.node(id_of(&graph, 7)).and_then(|node| node.port);
        assert_eq!(found, Some(port));
    }
}
