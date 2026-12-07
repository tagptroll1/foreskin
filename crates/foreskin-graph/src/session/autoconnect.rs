//! Linking open inputs and outputs to the nearest matching node (`GraphAutoconnect.cs`, and the
//! "Auto-connect disconnected inputs/outputs" menu entries of `BaseNodeElement`).

use std::collections::HashMap;

use super::Session;
use crate::links::LinkType;
use crate::nodes::{Node, NodeId, Point};
use crate::quality::ItemQualityPair;

fn manhattan_distance(a: Point, b: Point) -> i64 {
    (i64::from(a.x) - i64::from(b.x)).abs() + (i64::from(a.y) - i64::from(b.y)).abs()
}

/// The items of `node` on `side`.
fn items(node: &Node, side: LinkType) -> &[ItemQualityPair] {
    match side {
        LinkType::Input => node.inputs(),
        LinkType::Output => node.outputs(),
    }
}

fn opposite(side: LinkType) -> LinkType {
    match side {
        LinkType::Input => LinkType::Output,
        LinkType::Output => LinkType::Input,
    }
}

impl Session {
    /// The Autoconnect button: links every unlinked input to the nearest other node putting
    /// out its item. Returns the number of links made.
    pub fn autoconnect(&mut self) -> usize {
        let all: Vec<NodeId> = self.graph.nodes().map(Node::id).collect();
        let open = self.open_items(&all, LinkType::Input);
        let providers = self.providers(&all, LinkType::Output);
        self.connect(&open, &providers, LinkType::Input)
    }

    /// "Auto-connect disconnected inputs" (`side` input) or "outputs" of a selection: only
    /// selected nodes without open items on that side are connected to.
    pub fn autoconnect_selected(&mut self, selected: &[NodeId], side: LinkType) -> usize {
        let open = self.open_items(selected, side);
        let others: Vec<NodeId> = selected
            .iter()
            .copied()
            .filter(|id| open.iter().all(|(open, _)| open != id))
            .collect();
        let providers = self.providers(&others, opposite(side));
        self.connect(&open, &providers, side)
    }

    /// The unlinked items on `side` of each node that has any.
    fn open_items(&self, ids: &[NodeId], side: LinkType) -> Vec<(NodeId, Vec<ItemQualityPair>)> {
        ids.iter()
            .filter_map(|&id| {
                let node = self.graph.node(id)?;
                let open: Vec<ItemQualityPair> = items(node, side)
                    .iter()
                    .copied()
                    .filter(|&item| self.tab_links(id, side, item).is_empty())
                    .collect();
                (!open.is_empty()).then_some((id, open))
            })
            .collect()
    }

    fn providers(&self, ids: &[NodeId], side: LinkType) -> HashMap<ItemQualityPair, Vec<NodeId>> {
        let mut providers: HashMap<ItemQualityPair, Vec<NodeId>> = HashMap::new();
        for node in ids.iter().filter_map(|&id| self.graph.node(id)) {
            for &item in items(node, side) {
                providers.entry(item).or_default().push(node.id());
            }
        }
        providers
    }

    fn connect(
        &mut self,
        open: &[(NodeId, Vec<ItemQualityPair>)],
        providers: &HashMap<ItemQualityPair, Vec<NodeId>>,
        side: LinkType,
    ) -> usize {
        let mut created = 0;
        for (id, items) in open {
            for &item in items {
                let Some(candidates) = providers.get(&item) else {
                    continue;
                };
                let from = self.graph[*id].location;
                let nearest = candidates
                    .iter()
                    .copied()
                    .filter(|other| other != id)
                    .min_by_key(|&other| manhattan_distance(self.graph[other].location, from));
                let Some(other) = nearest else { continue };
                let (supplier, consumer) = match side {
                    LinkType::Input => (other, *id),
                    LinkType::Output => (*id, other),
                };
                // Both ends list the item, so this cannot fail.
                if self.graph.create_link(&self.data, supplier, consumer, item).is_ok() {
                    created += 1;
                }
            }
        }
        if created > 0 {
            self.recalculate();
        }
        created
    }
}
