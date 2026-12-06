//! Spoil and plant nodes in a graph (`SpoilNodeController`, `PlantNodeController`).

use foreskin_data::model::{DataCache, ItemId, PlantProcessId, QualityId};

use super::{Graph, GraphError};
use crate::links::LinkId;
use crate::nodes::{NodeId, NodeKind, PlantNode, Point, SpoilNode};
use crate::quality::ItemQualityPair;

impl Graph {
    /// A node turning `input` into `output` (normally the item's spoil result) of the same
    /// quality.
    pub fn create_spoil_node(
        &mut self,
        data: &DataCache,
        input: ItemQualityPair,
        output: ItemId,
        location: Point,
    ) -> NodeId {
        let node = SpoilNode::new(input, output);
        self.add_node(data, NodeKind::Spoil(node), location)
    }

    /// A node turning `input` into what it spoils into.
    pub fn create_spoil_node_for(
        &mut self,
        data: &DataCache,
        input: ItemQualityPair,
        location: Point,
    ) -> Result<NodeId, GraphError> {
        let output = data[input.item]
            .spoil_result
            .ok_or(GraphError::NoSpoilResult(input.item))?;
        Ok(self.create_spoil_node(data, input, output, location))
    }

    /// A node growing the seed of `process`, at the quality of the seed.
    pub fn create_plant_node(
        &mut self,
        data: &DataCache,
        process: PlantProcessId,
        quality: QualityId,
        location: Point,
    ) -> Result<NodeId, GraphError> {
        let node = PlantNode::new(data, process, quality).ok_or(GraphError::NoSeed(process))?;
        Ok(self.add_node(data, NodeKind::Plant(node), location))
    }

    /// Points a spoil node at the current spoil result of its item, dropping its output links
    /// if that changes the output.
    pub fn update_spoil_result(&mut self, data: &DataCache, id: NodeId) -> Result<(), GraphError> {
        let NodeKind::Spoil(node) = self.node(id).ok_or(GraphError::UnknownNode(id))?.kind() else {
            return Err(GraphError::NotASpoilNode(id));
        };
        if node.correct_output(data).is_none_or(|correct| correct == node.output()) {
            return Ok(());
        }
        self.delete_output_links(data, id, |_| true);
        if let Some(NodeKind::Spoil(spoil)) = self.nodes.get_mut(&id).map(|n| n.kind_mut()) {
            spoil.update_spoil_result(data);
        }
        self.update_node_state(data, id, true);
        Ok(())
    }

    /// Points a plant node at the current plant process of its seed, dropping its output links
    /// for items the new process does not make.
    pub fn update_plant_result(&mut self, data: &DataCache, id: NodeId) -> Result<(), GraphError> {
        let node = self.nodes.get_mut(&id).ok_or(GraphError::UnknownNode(id))?;
        let NodeKind::Plant(plant) = node.kind_mut() else {
            return Err(GraphError::NotAPlantNode(id));
        };
        if !plant.update_plant_result(data) {
            return Ok(());
        }
        let products: Vec<ItemId> = plant.outputs().iter().map(|o| o.item).collect();
        self.delete_output_links(data, id, |link| !products.contains(&link.item));
        self.update_node_state(data, id, true);
        Ok(())
    }

    fn delete_output_links(&mut self, data: &DataCache, id: NodeId, which: impl Fn(ItemQualityPair) -> bool) {
        let links: Vec<LinkId> = self[id]
            .output_links
            .iter()
            .copied()
            .filter(|&l| which(self[l].item))
            .collect();
        for link in links {
            if self.links.contains_key(&link) {
                let _ = self.delete_link(data, link);
            }
        }
    }
}
