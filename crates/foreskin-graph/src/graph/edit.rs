//! Adding, removing and changing nodes and links, and keeping node states current.

use std::collections::HashSet;

use foreskin_data::model::{DataCache, EntityId};
use thiserror::Error;

use super::Graph;
use crate::links::{LinkId, LinkType, NodeLink, is_possible_connection};
use crate::nodes::{ItemNode, Node, NodeId, NodeKind, PassthroughNode, Point, RateType, RecipeNode, Resolution};
use crate::quality::{ItemQualityPair, RecipeQualityPair};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum GraphError {
    #[error("node {} is not part of the graph", .0.0)]
    UnknownNode(NodeId),
    #[error("link {} is not part of the graph", .0.0)]
    UnknownLink(LinkId),
    #[error("node {} does not put out the link's item", .0.0)]
    NotAnOutput(NodeId),
    #[error("node {} does not take the link's item", .0.0)]
    NotAnInput(NodeId),
}

impl Graph {
    pub fn create_supplier_node(&mut self, data: &DataCache, item: ItemQualityPair, location: Point) -> NodeId {
        self.add_node(data, NodeKind::Supplier(ItemNode::new(item)), location)
    }

    pub fn create_consumer_node(&mut self, data: &DataCache, item: ItemQualityPair, location: Point) -> NodeId {
        self.add_node(data, NodeKind::Consumer(ItemNode::new(item)), location)
    }

    pub fn create_passthrough_node(&mut self, data: &DataCache, item: ItemQualityPair, location: Point) -> NodeId {
        let node = PassthroughNode::new(item, self.default_to_simple_passthrough_nodes);
        self.add_node(data, NodeKind::Passthrough(node), location)
    }

    /// A placeholder recipe node (see [`RecipeNode`]) with a given assembler.
    pub fn create_recipe_placeholder(
        &mut self,
        data: &DataCache,
        recipe: RecipeQualityPair,
        assembler: EntityId,
        location: Point,
    ) -> NodeId {
        let node = RecipeNode::new(data, recipe, assembler);
        self.add_node(data, NodeKind::Recipe(node), location)
    }

    fn add_node(&mut self, data: &DataCache, kind: NodeKind, location: Point) -> NodeId {
        let id = NodeId(self.next_node_id);
        self.next_node_id += 1;
        let node = Node::new(id, kind, location, self.default_node_direction);
        self.nodes.insert(id, node);
        self.update_node_state(data, id, true);
        id
    }

    /// Links an output of `supplier` to an input of `consumer`; returns the existing link if
    /// there is one. A link that breaks temperature limits is created as invalid.
    pub fn create_link(
        &mut self,
        data: &DataCache,
        supplier: NodeId,
        consumer: NodeId,
        item: ItemQualityPair,
    ) -> Result<LinkId, GraphError> {
        let source = self.node(supplier).ok_or(GraphError::UnknownNode(supplier))?;
        let target = self.node(consumer).ok_or(GraphError::UnknownNode(consumer))?;
        if !source.outputs().contains(&item) {
            return Err(GraphError::NotAnOutput(supplier));
        }
        if !target.inputs().contains(&item) {
            return Err(GraphError::NotAnInput(consumer));
        }
        let existing = source.output_links.iter().find(|&&l| {
            let link = &self[l];
            link.item == item && link.consumer == consumer
        });
        if let Some(&existing) = existing {
            return Ok(existing);
        }

        let valid = is_possible_connection(data, self, item, supplier, consumer);
        let id = self.attach_link(supplier, consumer, item, valid);
        self.update_linked_states(data, id, supplier, consumer);
        Ok(id)
    }

    fn attach_link(&mut self, supplier: NodeId, consumer: NodeId, item: ItemQualityPair, valid: bool) -> LinkId {
        let id = LinkId(self.next_link_id);
        self.next_link_id += 1;
        let link = NodeLink {
            id,
            supplier,
            consumer,
            item,
            throughput_per_sec: 0.0,
            valid,
        };
        self.links.insert(id, link);
        if let Some(node) = self.nodes.get_mut(&supplier) {
            node.output_links.push(id);
        }
        if let Some(node) = self.nodes.get_mut(&consumer) {
            node.input_links.push(id);
        }
        id
    }

    /// A link no check was made for, for tests of the checks themselves.
    #[cfg(test)]
    pub(crate) fn force_link(&mut self, supplier: NodeId, consumer: NodeId, item: ItemQualityPair) -> LinkId {
        self.attach_link(supplier, consumer, item, false)
    }

    pub fn delete_link(&mut self, data: &DataCache, id: LinkId) -> Result<(), GraphError> {
        let link = self.links.remove(&id).ok_or(GraphError::UnknownLink(id))?;
        if let Some(node) = self.nodes.get_mut(&link.supplier) {
            node.output_links.retain(|&l| l != id);
        }
        if let Some(node) = self.nodes.get_mut(&link.consumer) {
            node.input_links.retain(|&l| l != id);
        }
        self.update_linked_states(data, id, link.supplier, link.consumer);
        Ok(())
    }

    /// Deletes the node and its links.
    pub fn delete_node(&mut self, data: &DataCache, id: NodeId) -> Result<(), GraphError> {
        let node = self.node(id).ok_or(GraphError::UnknownNode(id))?;
        let links: Vec<LinkId> = node.input_links.iter().chain(&node.output_links).copied().collect();
        for link in links {
            // A link from the node to itself is listed twice.
            if self.links.contains_key(&link) {
                self.delete_link(data, link)?;
            }
        }
        self.nodes.remove(&id);
        Ok(())
    }

    /// Removes everything and restarts node ids at 0.
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.links.clear();
        self.serialize_node_ids = None;
        self.next_node_id = 0;
    }

    /// Recomputes a node's state. `make_dirty` marks it for the next solve.
    pub fn update_node_state(&mut self, data: &DataCache, id: NodeId, make_dirty: bool) {
        let valid = self.all_links_valid(id);
        let connected = self.all_links_connected(id);
        if let Some(node) = self.nodes.get_mut(&id) {
            if make_dirty {
                node.clean = false;
            }
            node.update_state(data, valid, connected);
        }
    }

    pub fn update_node_states(&mut self, data: &DataCache, make_dirty: bool) {
        let ids: Vec<NodeId> = self.nodes.keys().copied().collect();
        for id in ids {
            self.update_node_state(data, id, make_dirty);
        }
    }

    pub fn all_links_valid(&self, id: NodeId) -> bool {
        let node = &self[id];
        node.input_links
            .iter()
            .chain(&node.output_links)
            .all(|&l| self[l].valid)
    }

    /// Whether every input and output item has at least one link.
    pub fn all_links_connected(&self, id: NodeId) -> bool {
        let node = &self[id];
        let linked = |links: &[LinkId], item: &ItemQualityPair| links.iter().any(|&l| self[l].item == *item);
        node.inputs().iter().all(|i| linked(&node.input_links, i))
            && node.outputs().iter().all(|o| linked(&node.output_links, o))
    }

    /// After a link was added or removed: updates both ends and every node connected to them
    /// through passthroughs.
    fn update_linked_states(&mut self, data: &DataCache, changed: LinkId, supplier: NodeId, consumer: NodeId) {
        for (end, side) in [(supplier, LinkType::Input), (consumer, LinkType::Output)] {
            let mut visited = HashSet::from([changed]);
            let mut pending = vec![end];
            while let Some(id) = pending.pop() {
                self.update_node_state(data, id, true);
                let node = &self[id];
                if !matches!(node.kind(), NodeKind::Passthrough(_)) {
                    continue;
                }
                // From the supplier the walk goes on upwards, from the consumer downwards.
                let onwards = match side {
                    LinkType::Input => &node.input_links,
                    LinkType::Output => &node.output_links,
                };
                for &link in onwards {
                    if visited.insert(link) {
                        pending.push(match side {
                            LinkType::Input => self[link].supplier,
                            LinkType::Output => self[link].consumer,
                        });
                    }
                }
            }
        }
    }

    pub fn set_rate_type(&mut self, data: &DataCache, id: NodeId, rate_type: RateType) {
        if self[id].rate_type == rate_type {
            return;
        }
        if let Some(node) = self.nodes.get_mut(&id) {
            node.rate_type = rate_type;
        }
        self.update_node_state(data, id, true);
    }

    pub fn set_desired_rate_per_sec(&mut self, data: &DataCache, id: NodeId, rate: f64) {
        if self[id].desired_rate_per_sec == rate {
            return;
        }
        if let Some(node) = self.nodes.get_mut(&id) {
            node.desired_rate_per_sec = rate;
        }
        self.update_node_state(data, id, true);
    }

    /// Sets the value the user types for a node, here a flow rate in the graph's rate unit.
    /// Always marks the node for the next solve.
    pub fn set_desired_set_value(&mut self, data: &DataCache, id: NodeId, value: f64) {
        if self.desired_set_value(id) != value {
            self.set_desired_rate_per_sec(data, id, value / self.rate_unit.multiplier());
        }
        self.update_node_state(data, id, true);
    }

    /// The fixes offered for a node's errors. A node with any error of its own, invalid links
    /// included, only offers to be deleted.
    pub fn error_resolutions(&self, id: NodeId) -> Vec<Resolution> {
        let has_errors = match self[id].kind() {
            NodeKind::Supplier(node) | NodeKind::Consumer(node) => !node.error_set().is_empty(),
            NodeKind::Passthrough(node) => !node.error_set().is_empty(),
            NodeKind::Recipe(_) | NodeKind::Spoil | NodeKind::Plant => false,
        };
        if has_errors {
            vec![Resolution::DeleteNode]
        } else if !self.all_links_valid(id) {
            vec![Resolution::DeleteInvalidLinks]
        } else {
            Vec::new()
        }
    }

    pub fn apply_resolution(&mut self, data: &DataCache, id: NodeId, resolution: Resolution) -> Result<(), GraphError> {
        match resolution {
            Resolution::DeleteNode => self.delete_node(data, id),
            Resolution::DeleteInvalidLinks => {
                let node = self.node(id).ok_or(GraphError::UnknownNode(id))?;
                let invalid: Vec<LinkId> = node
                    .input_links
                    .iter()
                    .chain(&node.output_links)
                    .copied()
                    .filter(|&l| !self[l].valid)
                    .collect();
                for link in invalid {
                    if self.links.contains_key(&link) {
                        self.delete_link(data, link)?;
                    }
                }
                Ok(())
            }
        }
    }
}
