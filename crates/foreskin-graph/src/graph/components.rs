//! Splitting the graph into independent groups, solved one at a time.

use std::collections::BTreeSet;

use super::Graph;
use crate::nodes::NodeId;

impl Graph {
    /// Groups of nodes connected by links in either direction, ordered by their oldest node,
    /// each listing its nodes oldest first. Without `include_clean`, groups whose nodes are
    /// all unchanged since the last solve are left out.
    pub fn connected_components(&self, include_clean: bool) -> Vec<Vec<NodeId>> {
        let mut unvisited: BTreeSet<NodeId> = self.nodes.keys().copied().collect();
        let mut components = Vec::new();

        while let Some(start) = unvisited.pop_first() {
            let mut group = BTreeSet::new();
            let mut all_clean = true;
            let mut pending = vec![start];
            while let Some(id) = pending.pop() {
                group.insert(id);
                let node = &self[id];
                all_clean &= node.is_clean();
                let suppliers = node.input_links().iter().map(|&l| self[l].supplier());
                let consumers = node.output_links().iter().map(|&l| self[l].consumer());
                for next in suppliers.chain(consumers) {
                    if unvisited.remove(&next) {
                        pending.push(next);
                    }
                }
            }
            if !all_clean || include_clean {
                components.push(group.into_iter().collect());
            }
        }
        components
    }
}
