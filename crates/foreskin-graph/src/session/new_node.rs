//! Adding the node picked in a chooser, possibly linked to the node the link was dragged from
//! (`ProductionGraphViewer.AddNewNode`, `ProcessNodeRequest`).

use foreskin_data::model::{ItemId, PlantProcessId, QualityId};

use super::{Session, SessionError};
use crate::graph::GraphError;
use crate::nodes::{NodeDirection, NodeId, Point};
use crate::quality::{AssemblerQualityPair, ItemQualityPair, RecipeQualityPair};
use crate::selectors::{AssemblerStyle, ordered_assemblers};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewNode {
    Supplier(ItemQualityPair),
    Consumer(ItemQualityPair),
    Passthrough(ItemQualityPair),
    Spoil {
        input: ItemQualityPair,
        output: ItemId,
    },
    Plant {
        process: PlantProcessId,
        quality: QualityId,
    },
    Recipe(RecipeQualityPair),
}

/// How the new node relates to an existing one (`NewNodeType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connect {
    Disconnected,
    /// The new node consumes the item from `origin`.
    Consumer(NodeId),
    /// The new node supplies the item to `origin`.
    Supplier(NodeId),
}

/// The direction of a node added next to `origin`: the default one, unless smart directions
/// are on and a link is being dragged; then the origin's, flipped for a U shaped link.
pub fn linked_direction(
    default: NodeDirection,
    origin: NodeDirection,
    smart_direction: bool,
    drag_u_shaped: Option<bool>,
) -> NodeDirection {
    match drag_u_shaped {
        Some(u_shaped) if smart_direction => match (u_shaped, origin) {
            (false, direction) => direction,
            (true, NodeDirection::Up) => NodeDirection::Down,
            (true, NodeDirection::Down) => NodeDirection::Up,
        },
        _ => default,
    }
}

impl Session {
    /// Adds `new` at `location` (already snapped to the grid). `item` is the item the chooser
    /// was opened for: a recipe that neither takes nor makes it as asked gets an assembler
    /// burning it, or the fuel it is left over from. A node connected to another is linked on
    /// `item` and gets `direction`.
    pub fn add_node(
        &mut self,
        new: NewNode,
        item: Option<ItemQualityPair>,
        connect: Connect,
        location: Point,
        direction: NodeDirection,
    ) -> Result<NodeId, SessionError> {
        let data = &*self.data;
        let id = match new {
            NewNode::Supplier(item) => self.graph.create_supplier_node(data, item, location),
            NewNode::Consumer(item) => self.graph.create_consumer_node(data, item, location),
            NewNode::Passthrough(item) => self.graph.create_passthrough_node(data, item, location),
            NewNode::Spoil { input, output } => self.graph.create_spoil_node(data, input, output, location),
            NewNode::Plant { process, quality } => self.graph.create_plant_node(data, process, quality, location)?,
            NewNode::Recipe(recipe) => self.graph.create_recipe_node(data, recipe, location)?,
        };
        let result = self.finish_new_node(id, new, item, connect, direction);
        self.recalculate();
        result.map(|()| id)
    }

    fn finish_new_node(
        &mut self,
        id: NodeId,
        new: NewNode,
        item: Option<ItemQualityPair>,
        connect: Connect,
        direction: NodeDirection,
    ) -> Result<(), SessionError> {
        if let (NewNode::Recipe(recipe), Some(item)) = (new, item) {
            self.burn_item(id, recipe, item.item, connect)?;
        }
        match (connect, item) {
            (Connect::Consumer(origin), Some(item)) => {
                self.set_direction(id, direction);
                self.graph.create_link(&self.data, origin, id, item)?;
            }
            (Connect::Supplier(origin), Some(item)) => {
                self.set_direction(id, direction);
                self.graph.create_link(&self.data, id, origin, item)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn burn_item(
        &mut self,
        id: NodeId,
        recipe: RecipeQualityPair,
        item: ItemId,
        connect: Connect,
    ) -> Result<(), SessionError> {
        let data = &*self.data;
        let definition = &data[recipe.recipe];
        let takes = definition.ingredients.iter().any(|i| i.item == item);
        let makes = definition.products.iter().any(|p| p.item == item);
        let needs_fuel = match connect {
            Connect::Consumer(_) => !takes,
            Connect::Supplier(_) => !makes,
            Connect::Disconnected => !takes && !makes,
        };
        if !needs_fuel {
            return Ok(());
        }

        let style = match self.graph.assembler_style {
            AssemblerStyle::Best | AssemblerStyle::BestBurner | AssemblerStyle::BestNonBurner => {
                AssemblerStyle::BestBurner
            }
            _ => AssemblerStyle::WorstBurner,
        };
        let options = ordered_assemblers(data, recipe.recipe, style);
        let burning = |fuel: ItemId| options.iter().copied().find(|&a| data[a].fuels.contains(fuel));
        let origin = data[item].fuel_origin;
        let disconnected = connect == Connect::Disconnected;

        let consumer = matches!(connect, Connect::Consumer(_));
        let supplier = matches!(connect, Connect::Supplier(_));

        let (assembler, fuel) = if consumer || (disconnected && burning(item).is_some()) {
            (burning(item), item)
        } else if supplier || (disconnected && origin.and_then(burning).is_some()) {
            match origin {
                Some(origin) => (burning(origin), origin),
                None => (None, item),
            }
        } else {
            return Ok(());
        };
        let quality = self
            .graph
            .default_assembler_quality
            .ok_or(GraphError::NoDefaultAssemblerQuality)?;
        let assembler = assembler.ok_or(GraphError::NoAssembler(recipe.recipe))?;
        self.change_recipe(id, |data, node, fuels| {
            node.change_assembler(data, AssemblerQualityPair::new(assembler, quality), fuels);
            node.change_fuel(data, Some(fuel), fuels);
        })
    }
}
