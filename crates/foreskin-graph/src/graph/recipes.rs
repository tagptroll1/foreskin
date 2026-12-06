//! Recipe nodes in a graph: creating them with the default assembler, modules and fuel,
//! editing them (inputs, outputs and links follow), and the figures that need the node's links.

use std::collections::HashSet;

use foreskin_data::model::{DataCache, EntityKind, FRange};

use super::{Graph, GraphError};
use crate::links::{LinkId, LinkType, temperature_range};
use crate::nodes::{NodeId, NodeKind, Point, RecipeNode};
use crate::quality::{AssemblerQualityPair, RecipeQualityPair};

/// The figures of a recipe node at its solved rate, per rate unit where they are rates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecipeTotals {
    /// The solved number of assemblers.
    pub assemblers: f64,
    pub crafts: f64,
    pub fuel_consumption: f64,
    /// Watts.
    pub assembler_electrical_consumption: f64,
    /// Watts, with the temperature of the incoming fuel taken into account.
    pub generator_electrical_production: f64,
    pub beacons: i32,
    /// Watts.
    pub beacon_electrical_consumption: f64,
}

impl Graph {
    /// A recipe node with the given assembler and nothing else set: no fuel, modules or
    /// beacon (`CreateRecipeNodeWithSetup`, for saves and tests).
    pub fn create_recipe_node_with(
        &mut self,
        data: &DataCache,
        recipe: RecipeQualityPair,
        assembler: AssemblerQualityPair,
        location: Point,
    ) -> NodeId {
        let node = RecipeNode::new(
            data,
            recipe,
            assembler,
            self.max_quality_steps,
            self.rate_unit.multiplier(),
        );
        self.add_node(data, NodeKind::Recipe(Box::new(node)), location)
    }

    /// A recipe node with the default assembler (by `assembler_style`, at the default
    /// assembler quality), its default fuel and the modules of `module_style`.
    pub fn create_recipe_node(
        &mut self,
        data: &DataCache,
        recipe: RecipeQualityPair,
        location: Point,
    ) -> Result<NodeId, GraphError> {
        let quality = self
            .default_assembler_quality
            .ok_or(GraphError::NoDefaultAssemblerQuality)?;
        let first = data[recipe.recipe]
            .assemblers
            .iter()
            .next()
            .ok_or(GraphError::NoAssembler(recipe.recipe))?;
        let id = self.create_recipe_node_with(data, recipe, AssemblerQualityPair::new(first, quality), location);

        let (assembler_style, module_style) = (self.assembler_style, self.module_style);
        let mut fuels = std::mem::take(&mut self.fuel_selector);
        let result = self.edit_recipe(data, id, |node| {
            node.auto_set_assembler(data, assembler_style, &mut fuels);
            node.auto_set_assembler_modules(data, module_style);
        });
        self.fuel_selector = fuels;
        result.map(|()| id)
    }

    /// Changes a recipe node with `change`, then refreshes its inputs and outputs, drops the
    /// links that no longer fit and updates its state.
    pub fn edit_recipe<R>(
        &mut self,
        data: &DataCache,
        id: NodeId,
        change: impl FnOnce(&mut RecipeNode) -> R,
    ) -> Result<R, GraphError> {
        let node = self.nodes.get_mut(&id).ok_or(GraphError::UnknownNode(id))?;
        let NodeKind::Recipe(recipe) = node.kind_mut() else {
            return Err(GraphError::NotARecipe(id));
        };
        let result = change(recipe);
        self.refresh_recipe(data, id);
        Ok(result)
    }

    /// Rebuilds inputs and outputs (for the temperatures that reach the fuel as they are now)
    /// and deletes the links whose item the node no longer takes or makes.
    fn refresh_recipe(&mut self, data: &DataCache, id: NodeId) {
        let range = self.fuel_temperatures_of(data, id);
        let rate_multiplier = self.rate_unit.multiplier();
        let Some(node) = self.nodes.get_mut(&id) else { return };
        let NodeKind::Recipe(recipe) = node.kind_mut() else {
            return;
        };
        recipe.set_fuel_temperatures(range);
        recipe.update_inputs_and_outputs(data, rate_multiplier);

        let (inputs, outputs) = (recipe.inputs().to_vec(), recipe.outputs().to_vec());
        let stale: Vec<LinkId> = node
            .input_links
            .iter()
            .filter(|&&l| !inputs.contains(&self.links[&l].item))
            .chain(
                node.output_links
                    .iter()
                    .filter(|&&l| !outputs.contains(&self.links[&l].item)),
            )
            .copied()
            .collect();
        for link in stale {
            // A link from the node to itself is listed twice.
            if self.links.contains_key(&link) {
                let _ = self.delete_link(data, link);
            }
        }
        self.update_node_state(data, id, true);
    }

    /// After the graph's maximum number of quality steps changed: gives it to every recipe
    /// node and refreshes them (products may change, and links with them).
    pub fn update_node_max_qualities(&mut self, data: &DataCache) {
        let steps = self.max_quality_steps;
        let ids: Vec<NodeId> = self
            .nodes
            .iter()
            .filter(|(_, n)| matches!(n.kind(), NodeKind::Recipe(_)))
            .map(|(&id, _)| id)
            .collect();
        for id in ids {
            let _ = self.edit_recipe(data, id, |node| node.set_max_quality_steps(steps));
        }
    }

    /// The temperatures reaching the fuel input of a recipe node of a temperature dependent
    /// fuel burner; ignored for any other node.
    pub(super) fn fuel_temperatures_of(&self, data: &DataCache, id: NodeId) -> FRange {
        let NodeKind::Recipe(node) = self[id].kind() else {
            return FRange::ignored();
        };
        if !data[node.assembler()].is_temperature_fluid_burner {
            return FRange::ignored();
        }
        let fuel = node.fuel().filter(|&fuel| data[fuel].is_fluid());
        temperature_range(data, self, fuel, Some(id), LinkType::Output, false)
    }

    /// The temperature of the fluid a generator node burns, averaged over what flows in
    /// (weighted by the throughput of the links; passthrough nodes are looked through, and
    /// suppliers count as the operating temperature). `None` unless the node is a recipe node
    /// of a generator.
    pub fn generator_average_temperature(&self, data: &DataCache, id: NodeId) -> Option<f64> {
        let NodeKind::Recipe(node) = self[id].kind() else {
            return None;
        };
        let assembler = &data[node.assembler()];
        if assembler.kind != EntityKind::Generator {
            return None;
        }
        let fluid = data[node.recipe().recipe].ingredients.first()?.item;
        let mut walk = TemperatureWalk {
            graph: self,
            data,
            start: id,
            fluid,
            operation_temperature: assembler.operation_temperature,
            path: HashSet::new(),
        };
        Some(walk.average(id))
    }

    /// The figures of a recipe node at its solved rate; `None` for other nodes.
    pub fn recipe_totals(&self, data: &DataCache, id: NodeId) -> Option<RecipeTotals> {
        let NodeKind::Recipe(node) = self[id].kind() else {
            return None;
        };
        let rate_multiplier = self.rate_unit.multiplier();
        let assemblers = self.actual_set_value(data, id);
        let temperature = self.generator_average_temperature(data, id).unwrap_or(0.0);
        Some(RecipeTotals {
            assemblers,
            crafts: node.total_crafts(data, rate_multiplier),
            fuel_consumption: node.total_assembler_fuel_consumption(data, rate_multiplier),
            assembler_electrical_consumption: node.total_assembler_electrical_consumption(data, assemblers),
            generator_electrical_production: node.total_generator_electrical_production(data, temperature, assemblers),
            beacons: node.total_beacons(assemblers),
            beacon_electrical_consumption: node.total_beacon_electrical_consumption(data, assemblers),
        })
    }
}

struct TemperatureWalk<'a> {
    graph: &'a Graph,
    data: &'a DataCache,
    start: NodeId,
    fluid: foreskin_data::model::ItemId,
    operation_temperature: f64,
    /// Nodes being visited, so that a loop of passthrough nodes ends instead of repeating.
    path: HashSet<NodeId>,
}

impl TemperatureWalk<'_> {
    fn average(&mut self, id: NodeId) -> f64 {
        let graph = self.graph;
        let node = &graph[id];
        let looks_through = id == self.start || matches!(node.kind(), NodeKind::Passthrough(_));
        if looks_through {
            if !self.path.insert(id) {
                return self.operation_temperature;
            }
            let (mut flow, mut flow_temperature, mut temperature_sum) = (0.0, 0.0, 0.0);
            for &link in node.input_links() {
                let link = &graph[link];
                flow += link.throughput_per_sec;
                let temperature = self.average(link.supplier);
                flow_temperature += temperature * link.throughput_per_sec;
                temperature_sum += temperature;
            }
            self.path.remove(&id);
            return if flow != 0.0 {
                flow_temperature / flow
            } else if node.input_links().is_empty() {
                self.operation_temperature
            } else {
                temperature_sum / node.input_links().len() as f64
            };
        }
        match node.kind() {
            NodeKind::Recipe(recipe) => self.data[recipe.recipe().recipe]
                .product(self.fluid)
                .map_or(self.operation_temperature, |p| p.temperature),
            // A supplier is assumed to be at the best temperature: infinity would only make
            // the result infinite.
            _ => self.operation_temperature,
        }
    }
}
