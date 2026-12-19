//! Node and link commands (`ProductionGraphEditor.cs`, `BaseNodeController`, the selection
//! commands of `ProductionGraphViewer`). Commands that can change rates recalculate.

use foreskin_data::model::{ItemId, PlantProcessId, QualityId};

use super::{Grid, Session, SessionError};
use crate::links::{LinkId, LinkType};
use crate::nodes::{CarrierKind, NodeDirection, NodeId, NodeKind, Point, RateType};
use crate::quality::{ItemQualityPair, RecipeQualityPair};

impl Session {
    pub fn create_supplier_node(&mut self, item: ItemQualityPair, location: Point) -> NodeId {
        let id = self.graph.create_supplier_node(&self.data, item, location);
        self.recalculate();
        id
    }

    pub fn create_consumer_node(&mut self, item: ItemQualityPair, location: Point) -> NodeId {
        let id = self.graph.create_consumer_node(&self.data, item, location);
        self.recalculate();
        id
    }

    pub fn create_passthrough_node(&mut self, item: ItemQualityPair, location: Point) -> NodeId {
        let id = self.graph.create_passthrough_node(&self.data, item, location);
        self.recalculate();
        id
    }

    pub fn create_recipe_node(&mut self, recipe: RecipeQualityPair, location: Point) -> Result<NodeId, SessionError> {
        let id = self.graph.create_recipe_node(&self.data, recipe, location)?;
        self.recalculate();
        Ok(id)
    }

    pub fn create_spoil_node(&mut self, input: ItemQualityPair, output: ItemId, location: Point) -> NodeId {
        let id = self.graph.create_spoil_node(&self.data, input, output, location);
        self.recalculate();
        id
    }

    pub fn create_plant_node(
        &mut self,
        process: PlantProcessId,
        quality: QualityId,
        location: Point,
    ) -> Result<NodeId, SessionError> {
        let id = self.graph.create_plant_node(&self.data, process, quality, location)?;
        self.recalculate();
        Ok(id)
    }

    pub fn create_link(
        &mut self,
        supplier: NodeId,
        consumer: NodeId,
        item: ItemQualityPair,
    ) -> Result<LinkId, SessionError> {
        let id = self.graph.create_link(&self.data, supplier, consumer, item)?;
        self.recalculate();
        Ok(id)
    }

    /// Unknown ids are ignored.
    pub fn delete_node(&mut self, id: NodeId) {
        self.delete_nodes(&[id]);
    }

    pub fn delete_nodes(&mut self, ids: &[NodeId]) {
        for &id in ids {
            // An unknown id has nothing to delete.
            let _ = self.graph.delete_node(&self.data, id);
        }
        self.recalculate();
    }

    pub fn delete_link(&mut self, id: LinkId) {
        let _ = self.graph.delete_link(&self.data, id);
        self.recalculate();
    }

    /// "Delete connections" of an item tab: the links of `item` on one side of a node.
    pub fn delete_connections(&mut self, node: NodeId, side: LinkType, item: ItemQualityPair) {
        for id in self.tab_links(node, side, item) {
            let _ = self.graph.delete_link(&self.data, id);
        }
        self.recalculate();
    }

    pub(super) fn tab_links(&self, node: NodeId, side: LinkType, item: ItemQualityPair) -> Vec<LinkId> {
        let Some(node) = self.graph.node(node) else {
            return Vec::new();
        };
        let links = match side {
            LinkType::Input => node.input_links(),
            LinkType::Output => node.output_links(),
        };
        links
            .iter()
            .copied()
            .filter(|&l| self.graph[l].item() == item)
            .collect()
    }

    pub fn set_location(&mut self, id: NodeId, location: Point) {
        if let Some(node) = self.graph.node_mut(id) {
            node.location = location;
        }
    }

    /// Moves a selection (dragging and the arrow keys).
    pub fn move_nodes(&mut self, ids: &[NodeId], offset: Point) {
        for &id in ids {
            if let Some(node) = self.graph.node_mut(id) {
                node.location = Point::new(
                    node.location.x.wrapping_add(offset.x),
                    node.location.y.wrapping_add(offset.y),
                );
            }
        }
    }

    pub fn align_nodes(&mut self, ids: &[NodeId], grid: Grid) {
        for &id in ids {
            if let Some(node) = self.graph.node_mut(id) {
                node.location = grid.align_point(node.location);
            }
        }
    }

    pub fn set_direction(&mut self, id: NodeId, direction: NodeDirection) {
        if let Some(node) = self.graph.node_mut(id) {
            node.direction = direction;
        }
    }

    pub fn flip_nodes(&mut self, ids: &[NodeId]) {
        for &id in ids {
            if let Some(node) = self.graph.node_mut(id) {
                node.direction = match node.direction {
                    NodeDirection::Up => NodeDirection::Down,
                    NodeDirection::Down => NodeDirection::Up,
                };
            }
        }
    }

    /// Other nodes than passthroughs are left alone.
    pub fn set_simple_draw(&mut self, ids: &[NodeId], simple_draw: bool) {
        for &id in ids {
            if let Some(node) = self.graph.node_mut(id) {
                node.set_simple_draw(simple_draw);
            }
        }
    }

    /// Build progress; nothing is recalculated.
    pub fn set_completed(&mut self, ids: &[NodeId], completed: bool) {
        for &id in ids {
            if let Some(node) = self.graph.node_mut(id) {
                node.set_completed(completed);
            }
        }
    }

    /// Counts one item tab's belts or inserters in `name` (an item name); `None` goes back to
    /// the global setting. Display only: nothing is recalculated.
    pub fn set_tab_carrier(
        &mut self,
        id: NodeId,
        side: LinkType,
        item: ItemQualityPair,
        kind: CarrierKind,
        name: Option<&str>,
    ) {
        if let Some(node) = self.graph.node_mut(id) {
            node.set_carrier(side, item, kind, name);
        }
    }

    pub fn set_key_node(&mut self, id: NodeId, key_node: bool) {
        if let Some(node) = self.graph.node_mut(id) {
            node.set_key_node(key_node);
        }
    }

    pub fn set_key_node_title(&mut self, id: NodeId, title: &str) {
        if let Some(node) = self.graph.node_mut(id) {
            node.set_key_node_title(title);
        }
    }

    pub fn set_rate_type(&mut self, id: NodeId, rate_type: RateType) {
        if self.graph.node(id).is_some() {
            self.graph.set_rate_type(&self.data, id, rate_type);
            self.recalculate();
        }
    }

    pub fn set_desired_set_value(&mut self, id: NodeId, value: f64) {
        if self.graph.node(id).is_some() {
            self.graph.set_desired_set_value(&self.data, id, value);
            self.recalculate();
        }
    }

    /// "Low priority" of a recipe node.
    pub fn set_low_priority(&mut self, id: NodeId, low_priority: bool) -> Result<(), SessionError> {
        self.edit_recipe(id, |_, node, _| node.set_low_priority(low_priority))
    }

    /// Copies of the passthrough nodes among `ids`, moved by `offset` and each linked to its
    /// original on `side`. Returns the new nodes. `drag_u_shaped`: see
    /// [`linked_direction`](super::linked_direction).
    pub fn add_passthrough_nodes(
        &mut self,
        ids: &[NodeId],
        side: LinkType,
        offset: Point,
        smart_direction: bool,
        drag_u_shaped: Option<bool>,
    ) -> Result<Vec<NodeId>, SessionError> {
        /// Half the height of a passthrough node.
        const HALF_HEIGHT: i32 = 48;

        let mut added = Vec::new();
        for &id in ids {
            let Some(node) = self.graph.node(id) else { continue };
            let NodeKind::Passthrough(passthrough) = node.kind() else {
                continue;
            };
            let (item, location) = (passthrough.item(), node.location);
            let direction = super::linked_direction(
                self.graph.default_node_direction,
                node.direction,
                smart_direction,
                drag_u_shaped,
            );
            let mut y_offset = match side {
                LinkType::Input => HALF_HEIGHT,
                LinkType::Output => -HALF_HEIGHT,
            };
            if direction == NodeDirection::Down {
                y_offset = -y_offset;
            }
            let at = Point::new(location.x + offset.x, location.y + y_offset + offset.y);
            let new = self.graph.create_passthrough_node(&self.data, item, at);
            self.set_direction(new, direction);
            match side {
                LinkType::Input => self.graph.create_link(&self.data, new, id, item)?,
                LinkType::Output => self.graph.create_link(&self.data, id, new, item)?,
            };
            added.push(new);
        }
        self.recalculate();
        Ok(added)
    }
}
