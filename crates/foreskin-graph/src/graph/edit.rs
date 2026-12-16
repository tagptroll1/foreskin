//! Adding, removing and changing nodes and links, and keeping node states current.

use std::collections::HashSet;

use foreskin_data::model::{DataCache, ItemId, PlantProcessId, RecipeId};
use thiserror::Error;

use super::Graph;
use crate::links::{LinkId, LinkType, NodeLink, is_possible_connection};
use crate::nodes::{
    ItemNode, Node, NodeId, NodeKind, PassthroughNode, Point, RateType, Resolution, plant_errors, recipe_errors,
    spoil_errors,
};
use crate::quality::ItemQualityPair;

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
    #[error("node {} is not a recipe node", .0.0)]
    NotARecipe(NodeId),
    #[error("node {} is not a spoil node", .0.0)]
    NotASpoilNode(NodeId),
    #[error("node {} is not a plant node", .0.0)]
    NotAPlantNode(NodeId),
    #[error("the graph has no default assembler quality")]
    NoDefaultAssemblerQuality,
    #[error("recipe {} has no assembler", .0.0)]
    NoAssembler(RecipeId),
    #[error("item {} does not spoil", .0.0)]
    NoSpoilResult(ItemId),
    #[error("plant process {} has no seed", .0.0)]
    NoSeed(PlantProcessId),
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

    pub(super) fn add_node(&mut self, data: &DataCache, kind: NodeKind, location: Point) -> NodeId {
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

    /// Puts the nodes and links of `snapshot` (an earlier state of this graph) in place of
    /// the current ones. Settings stay as they are, and so does the location of a node that
    /// is in both: undo does not move nodes. Ids are not reused. The caller recalculates.
    pub fn restore_nodes(&mut self, snapshot: &Graph) {
        let mut nodes = snapshot.nodes.clone();
        for (id, node) in &mut nodes {
            if let Some(current) = self.nodes.get(id) {
                node.location = current.location;
            }
        }
        self.nodes = nodes;
        self.links = snapshot.links.clone();
        self.next_node_id = self.next_node_id.max(snapshot.next_node_id);
        self.next_link_id = self.next_link_id.max(snapshot.next_link_id);
    }

    /// Recomputes a node's state. `make_dirty` marks it for the next solve.
    pub fn update_node_state(&mut self, data: &DataCache, id: NodeId, make_dirty: bool) {
        let valid = self.all_links_valid(id);
        let connected = self.all_links_connected(id);
        let fuel_temperatures = self.fuel_temperatures_of(data, id);
        if let Some(node) = self.nodes.get_mut(&id) {
            if make_dirty {
                node.clean = false;
            }
            node.update_state(data, valid, connected, fuel_temperatures);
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

    /// Sets the value the user types for a node: a flow rate in the graph's rate unit, or the
    /// number of assemblers, inventory slots or farming tiles of a recipe, spoil or plant
    /// node. Always marks the node for the next solve.
    pub fn set_desired_set_value(&mut self, data: &DataCache, id: NodeId, value: f64) {
        if matches!(
            self[id].kind(),
            NodeKind::Recipe(_) | NodeKind::Spoil(_) | NodeKind::Plant(_)
        ) {
            if let Some(node) = self.nodes.get_mut(&id) {
                node.desired_set_value = value;
            }
        } else if self.desired_set_value(data, id) != value {
            self.set_desired_rate_per_sec(data, id, value / self.rate_unit.multiplier());
        }
        self.update_node_state(data, id, true);
    }

    /// The fixes offered for a node's errors. A supplier, consumer or passthrough node with
    /// any error of its own, invalid links included, only offers to be deleted. Recipe nodes
    /// offer only the two fixes of every node here (`Session::error_fixes` adds their others).
    pub fn error_resolutions(&self, id: NodeId) -> Vec<Resolution> {
        let invalid_links = || {
            if self.all_links_valid(id) {
                Vec::new()
            } else {
                vec![Resolution::DeleteInvalidLinks]
            }
        };
        let delete_or_links = |has_errors: bool| {
            if has_errors {
                vec![Resolution::DeleteNode]
            } else {
                invalid_links()
            }
        };
        match self[id].kind() {
            NodeKind::Supplier(node) | NodeKind::Consumer(node) => delete_or_links(!node.error_set().is_empty()),
            NodeKind::Passthrough(node) => delete_or_links(!node.error_set().is_empty()),
            NodeKind::Recipe(node) => delete_or_links(node.error_set().contains(recipe_errors::RECIPE_MISSING)),
            NodeKind::Spoil(node) => {
                let set = node.error_set();
                let delete = spoil_errors::INPUT_ITEM_MISSING
                    | spoil_errors::OUTPUT_ITEM_MISSING
                    | spoil_errors::ITEM_DOESNT_SPOIL
                    | spoil_errors::QUALITY_MISSING;
                let mut fixes = if set.intersects(delete) {
                    vec![Resolution::DeleteNode]
                } else {
                    Vec::new()
                };
                if set.contains(spoil_errors::INVALID_SPOIL_RESULT) {
                    fixes.push(Resolution::UpdateSpoilResult);
                } else {
                    fixes.extend(invalid_links());
                }
                fixes
            }
            NodeKind::Plant(node) => {
                let set = node.error_set();
                let delete = plant_errors::INPUT_ITEM_MISSING
                    | plant_errors::PLANT_PROCESS_MISSING
                    | plant_errors::ITEM_DOESNT_GROW;
                let mut fixes = if set.intersects(delete) {
                    vec![Resolution::DeleteNode]
                } else {
                    Vec::new()
                };
                if set.contains(plant_errors::INVALID_GROW_RESULT) {
                    fixes.push(Resolution::UpdatePlantResult);
                } else {
                    fixes.extend(invalid_links());
                }
                fixes
            }
        }
    }

    pub fn apply_resolution(&mut self, data: &DataCache, id: NodeId, resolution: Resolution) -> Result<(), GraphError> {
        match resolution {
            Resolution::UpdateSpoilResult => self.update_spoil_result(data, id),
            Resolution::UpdatePlantResult => self.update_plant_result(data, id),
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
