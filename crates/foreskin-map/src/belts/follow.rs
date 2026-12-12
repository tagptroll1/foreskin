//! Following a belt line: all the belts that carry one stream, from its start to its end.

use std::collections::HashSet;

use super::graph::{BeltGraph, Edge, Entry, NodeId};
use super::piece::Kind;

/// Whether the edge is part of the line it leaves, not a line of its own that joins it.
fn continues(entry: Entry) -> bool {
    matches!(entry, Entry::Straight | Entry::Curve | Entry::Tunnel)
}

impl BeltGraph {
    fn is_splitter(&self, id: NodeId) -> bool {
        self.node(id).is_some_and(|node| node.piece.kind == Kind::Splitter)
    }

    /// The line through a node, first belt first: predecessors and successors through belts and
    /// undergrounds. It stops before a splitter and before a belt that is side-loaded, and
    /// does not go back through a side-load; a splitter alone is its own line.
    pub fn line(&self, start: NodeId) -> Vec<NodeId> {
        if self.node(start).is_none() {
            return Vec::new();
        }
        if self.is_splitter(start) {
            return vec![start];
        }
        let mut seen = HashSet::from([start]);
        let mut before = Vec::new();
        let mut at = start;
        while let Some(from) = self.before(at, &seen) {
            seen.insert(from);
            before.push(from);
            at = from;
        }
        before.reverse();
        let mut line = before;
        line.push(start);
        at = start;
        while let Some(to) = self.after(at, &seen) {
            seen.insert(to);
            line.push(to);
            at = to;
        }
        line
    }

    /// The belt that hands to `at` as part of its line, if it is not on the line yet.
    fn before(&self, at: NodeId, seen: &HashSet<NodeId>) -> Option<NodeId> {
        for (from, edge) in self.predecessors(at) {
            if continues(edge.entry) && !self.is_splitter(from) && !seen.contains(&from) {
                return Some(from);
            }
        }
        None
    }

    /// The belt `at` hands to as part of its line, if it is not on the line yet.
    fn after(&self, at: NodeId, seen: &HashSet<NodeId>) -> Option<NodeId> {
        let free = |edge: &&Edge| continues(edge.entry) && !self.is_splitter(edge.to) && !seen.contains(&edge.to);
        let edge = self.successors(at).iter().find(free)?;
        Some(edge.to)
    }
}

#[cfg(test)]
mod tests {
    use super::super::graph::tests::{belt, piece};
    use super::super::piece::Origin;
    use super::*;
    use crate::plan::{PlanDirection, PlanId, UndergroundKind};

    fn graph(pieces: Vec<super::super::piece::Piece>) -> BeltGraph {
        BeltGraph::build(pieces, &[])
    }

    fn node(graph: &BeltGraph, id: u32) -> NodeId {
        graph.node_of(Origin::Planned(PlanId(id))).unwrap()
    }

    fn ids(graph: &BeltGraph, line: &[NodeId]) -> Vec<u32> {
        let origin = |id: &NodeId| match graph.node(*id).map(|node| node.piece.origin) {
            Some(Origin::Planned(PlanId(number))) => number,
            _ => 0,
        };
        line.iter().map(origin).collect()
    }

    #[test]
    fn the_line_stops_at_a_splitter() {
        use PlanDirection::East;
        let graph = graph(vec![
            belt(1, 0, 0, East),
            belt(2, 1, 0, East),
            belt(3, 2, 0, East),
            piece(4, Kind::Splitter, (3, 0), East),
            belt(5, 4, 0, East),
        ]);
        assert_eq!(ids(&graph, &graph.line(node(&graph, 2))), [1, 2, 3]);
        assert_eq!(ids(&graph, &graph.line(node(&graph, 5))), [5]);
        assert_eq!(ids(&graph, &graph.line(node(&graph, 4))), [4]);
    }

    #[test]
    fn the_line_stops_at_a_side_load() {
        use PlanDirection::{East, South};
        let graph = graph(vec![
            belt(1, 0, 1, East),
            belt(2, 1, 1, East),
            belt(3, 2, 1, East),
            belt(4, 1, 0, South),
            belt(5, 1, -1, South),
        ]);
        assert_eq!(ids(&graph, &graph.line(node(&graph, 2))), [1, 2, 3]);
        assert_eq!(ids(&graph, &graph.line(node(&graph, 5))), [5, 4]);
    }

    #[test]
    fn the_line_goes_through_undergrounds_and_curves() {
        use PlanDirection::{East, South};
        let tunnel = |id, kind, x| piece(id, Kind::Underground(kind), (x, 0), East);
        let graph = graph(vec![
            belt(1, -1, 0, East),
            tunnel(2, UndergroundKind::Input, 0),
            tunnel(3, UndergroundKind::Output, 3),
            belt(4, 4, 0, East),
            belt(5, 5, 0, South),
            belt(6, 5, 1, South),
        ]);
        let all = [1, 2, 3, 4, 5, 6];
        for start in all {
            assert_eq!(ids(&graph, &graph.line(node(&graph, start))), all, "from {start}");
        }
    }

    #[test]
    fn a_ring_ends() {
        use PlanDirection::{East, North, South, West};
        let graph = graph(vec![
            belt(1, 0, 0, East),
            belt(2, 1, 0, South),
            belt(3, 1, 1, West),
            belt(4, 0, 1, North),
        ]);
        assert_eq!(graph.line(node(&graph, 1)).len(), 4);
    }
}
