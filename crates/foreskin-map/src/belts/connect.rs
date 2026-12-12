//! Belts that join ports: where a drawn belt replaces an abstract link.

use super::graph::BeltGraph;
use crate::plan::{LinkTarget, Plan, PortRef};

/// The pairs of ports that a line of belts joins: the line through a belt of one port that has
/// a belt of another port on it.
pub fn connected_ports(graph: &BeltGraph) -> Vec<(PortRef, PortRef)> {
    let mut pairs = Vec::new();
    for (id, node) in graph.nodes() {
        let Some(from) = node.port else {
            continue;
        };
        for other in graph.line(id) {
            let Some(to) = graph.node(other).and_then(|node| node.port) else {
                continue;
            };
            if to != from && !pairs.contains(&(from, to)) && !pairs.contains(&(to, from)) {
                pairs.push((from, to));
            }
        }
    }
    pairs
}

impl Plan {
    /// Removes the abstract links between ports that belts join; how many.
    pub fn replace_links_by_belts(&mut self, surface: &str, connected: &[(PortRef, PortRef)]) -> usize {
        let Some(found) = self.surfaces.get_mut(surface) else {
            return 0;
        };
        let before = found.links.len();
        found.links.retain(|link| {
            let LinkTarget::Port(to) = link.to else {
                return true;
            };
            !connected
                .iter()
                .any(|&(a, b)| (a, b) == (link.from, to) || (b, a) == (link.from, to))
        });
        before - found.links.len()
    }
}
