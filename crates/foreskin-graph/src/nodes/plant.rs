//! Plant nodes (`PlantNode.cs`): a seed growing into the products of a plant process. Their
//! set value is the number of farming tiles.

use foreskin_data::model::{DataCache, DataObject, PlantProcessId, QualityId};

use super::{Flags, NodeState};
use crate::quality::ItemQualityPair;

/// Error bits of plant nodes.
pub mod plant_errors {
    use super::Flags;

    pub const ITEM_DOESNT_GROW: Flags = Flags(0b0000_0000_0001);
    pub const INVALID_GROW_RESULT: Flags = Flags(0b0000_0000_0010);
    pub const INPUT_ITEM_MISSING: Flags = Flags(0b0000_0000_0100);
    pub const PLANT_PROCESS_MISSING: Flags = Flags(0b0000_0000_1000);
    pub const QUALITY_MISSING: Flags = Flags(0b0000_0001_0000);
    pub const INVALID_LINKS: Flags = Flags(0b1000_0000_0000);
}

#[derive(Debug, Clone)]
pub struct PlantNode {
    pub(crate) seed: ItemQualityPair,
    process: PlantProcessId,
    /// Products at the default quality, with the amount per planting.
    pub(crate) outputs: Vec<ItemQualityPair>,
    output_rates: Vec<f64>,
    errors: Flags,
}

impl PlantNode {
    /// `None` for a process without a seed (C# throws).
    pub(crate) fn new(data: &DataCache, process: PlantProcessId, quality: QualityId) -> Option<Self> {
        let seed = ItemQualityPair::new(data[process].seed?, quality);
        let mut node = Self {
            seed,
            process,
            outputs: Vec::new(),
            output_rates: Vec::new(),
            errors: Flags::NONE,
        };
        node.update_outputs(data);
        Some(node)
    }

    pub fn seed(&self) -> ItemQualityPair {
        self.seed
    }

    pub fn plant_process(&self) -> PlantProcessId {
        self.process
    }

    pub fn error_set(&self) -> Flags {
        self.errors
    }

    /// Products (the default quality) in the order of the process.
    pub fn outputs(&self) -> &[ItemQualityPair] {
        &self.outputs
    }

    /// Amount of `item` per unit of the node's variable; `None` for an item the process does
    /// not make (C# throws).
    pub fn output_rate_for(&self, item: ItemQualityPair) -> Option<f64> {
        let index = self.outputs.iter().position(|&o| o == item)?;
        Some(self.output_rates[index])
    }

    fn update_outputs(&mut self, data: &DataCache) {
        let quality = data.default_quality();
        let products = &data[self.process].products;
        self.outputs = products
            .iter()
            .map(|&(item, _)| ItemQualityPair::new(item, quality))
            .collect();
        self.output_rates = products.iter().map(|&(_, amount)| amount).collect();
    }

    /// Points the node at the current plant process of its seed; true if that changed it (the
    /// caller then drops the output links the new products do not include).
    pub(crate) fn update_plant_result(&mut self, data: &DataCache) -> bool {
        match data[self.seed.item].plant_result {
            Some(process) if process != self.process => {
                self.process = process;
                self.update_outputs(data);
                true
            }
            _ => false,
        }
    }

    /// Farming tiles in use at the solved rate (per second): the rate times the grow time.
    pub fn actual_set_value(&self, data: &DataCache, actual_rate_per_sec: f64) -> f64 {
        actual_rate_per_sec * self.grow_time(data)
    }

    /// The rate (per second) of `tiles` farming tiles.
    pub fn desired_rate_per_sec(&self, data: &DataCache, tiles: f64) -> f64 {
        tiles / self.grow_time(data)
    }

    /// Of the seed's current plant process; 1 for a seed that does not grow.
    fn grow_time(&self, data: &DataCache) -> f64 {
        data[self.seed.item]
            .plant_result
            .map_or(1.0, |process| data[process].grow_time)
    }

    pub(super) fn evaluate(&mut self, data: &DataCache, links_valid: bool, links_connected: bool) -> NodeState {
        let seed = &data[self.seed.item];
        self.errors = Flags::NONE;

        if seed.plant_result.is_none() {
            self.errors.insert(plant_errors::ITEM_DOESNT_GROW);
        }
        if seed.plant_result != Some(self.process) {
            self.errors.insert(plant_errors::INVALID_GROW_RESULT);
        }
        if seed.is_missing {
            self.errors.insert(plant_errors::INPUT_ITEM_MISSING);
        }
        if data[self.process].is_missing {
            self.errors.insert(plant_errors::PLANT_PROCESS_MISSING);
        }
        if data[self.seed.quality].is_missing {
            self.errors.insert(plant_errors::QUALITY_MISSING);
        }
        if !links_valid {
            self.errors.insert(plant_errors::INVALID_LINKS);
        }

        if !self.errors.is_empty() {
            NodeState::Error
        } else if links_connected {
            NodeState::Clean
        } else {
            NodeState::MissingLink
        }
    }

    pub(super) fn error_messages(&self, data: &DataCache) -> Vec<String> {
        let mut errors = Vec::new();
        let item = data[self.seed.item].friendly_name();
        if self.errors.contains(plant_errors::INPUT_ITEM_MISSING) {
            errors.push(format!("> Item \"{item}\" doesnt exist in preset!"));
        }
        if self.errors.contains(plant_errors::PLANT_PROCESS_MISSING) {
            errors.push(format!("> Growth process for item \"{item}\" doesnt exist in preset!"));
        }
        if self.errors.contains(plant_errors::ITEM_DOESNT_GROW) {
            errors.push(format!("> Item \"{item}\" cant be planted!"));
        }
        if self.errors.contains(plant_errors::INVALID_GROW_RESULT) {
            errors.push(format!("> Growth result for item \"{item}\" doesnt match preset!"));
        }
        if self.errors.contains(plant_errors::QUALITY_MISSING) {
            let quality = data[self.seed.quality].friendly_name();
            errors.push(format!("> Quality \"{quality}\" doesnt exist in preset!"));
        }
        if self.errors.contains(plant_errors::INVALID_LINKS) {
            errors.push("> Some links are invalid!".to_string());
        }
        errors
    }
}

#[cfg(test)]
mod tests {
    use foreskin_data::model::PlantProcess;

    use super::*;
    use crate::graph::GraphError;
    use crate::nodes::{NodeKind, NodeState, Point, Resolution};
    use crate::test_util::TestContext;

    /// `tree` grows from `seed` in 10 seconds into 5 `fruit` and 2 `wood`.
    fn orchard() -> (TestContext, ItemQualityPair, PlantProcessId) {
        let mut ctx = TestContext::new();
        let seed = ctx.item("seed");
        let (fruit, wood) = (ctx.item("fruit").item, ctx.item("wood").item);
        let mut tree = PlantProcess::new("tree");
        tree.seed = Some(seed.item);
        tree.grow_time = 10.0;
        tree.add_product(fruit, 5.0);
        tree.add_product(wood, 2.0);
        let tree = ctx.data.insert_plant_process(tree);
        ctx.data[seed.item].plant_result = Some(tree);
        (ctx, seed, tree)
    }

    fn plant_node(kind: &NodeKind) -> &PlantNode {
        match kind {
            NodeKind::Plant(node) => node,
            other => panic!("not a plant node: {other:?}"),
        }
    }

    #[test]
    fn inputs_outputs_and_rates() {
        let (mut ctx, seed, tree) = orchard();
        let mut graph = ctx.graph();
        let id = graph
            .create_plant_node(&ctx.data, tree, ctx.quality, Point::default())
            .unwrap();
        let (fruit, wood) = (ctx.item("fruit"), ctx.item("wood"));

        assert_eq!(graph[id].inputs(), [seed]);
        assert_eq!(graph[id].outputs(), [fruit, wood]);
        assert_eq!(graph[id].describe(&ctx.data), "Plant Growth node for: seed (normal)");
        assert_eq!(graph[id].input_rate_for(seed), Some(1.0));
        assert_eq!(graph[id].output_rate_for(fruit), Some(5.0));
        assert_eq!(graph[id].output_rate_for(wood), Some(2.0));
        assert_eq!(graph[id].output_rate_for(seed), None);

        graph.set_solved_rate(id, 0.5);
        assert_eq!(graph.consume_rate(id, seed), Some(0.5));
        assert_eq!(graph.supply_rate(id, fruit), Some(2.5));
        assert_eq!(graph.supply_rate(id, seed), None);
        assert_eq!(graph[id].state(), NodeState::MissingLink);
    }

    #[test]
    fn set_value_is_farming_tiles() {
        let (ctx, _, tree) = orchard();
        let mut graph = ctx.graph();
        let id = graph
            .create_plant_node(&ctx.data, tree, ctx.quality, Point::default())
            .unwrap();
        assert_eq!(graph.set_value_description(id), "Number of farming tiles");
        assert_eq!(graph.max_desired_set_value(id), 1e7);

        // Two seeds a second, each taking 10 s to grow: 20 tiles.
        graph.set_solved_rate(id, 2.0);
        assert_eq!(graph.actual_set_value(&ctx.data, id), 20.0);
        graph.set_desired_set_value(&ctx.data, id, 5.0);
        assert_eq!(graph.desired_rate_per_sec(&ctx.data, id), 0.5);
    }

    #[test]
    fn a_process_without_a_seed_has_no_node() {
        let mut ctx = TestContext::new();
        let weed = ctx.data.insert_plant_process(PlantProcess::new("weed"));
        let mut graph = ctx.graph();
        assert_eq!(
            graph.create_plant_node(&ctx.data, weed, ctx.quality, Point::default()),
            Err(GraphError::NoSeed(weed))
        );
    }

    #[test]
    fn a_seed_that_does_not_grow_is_an_error() {
        let (mut ctx, seed, tree) = orchard();
        let mut graph = ctx.graph();
        let id = graph
            .create_plant_node(&ctx.data, tree, ctx.quality, Point::default())
            .unwrap();
        ctx.data[seed.item].plant_result = None;
        graph.update_node_states(&ctx.data, false);

        assert_eq!(
            plant_node(graph[id].kind()).error_set(),
            plant_errors::ITEM_DOESNT_GROW | plant_errors::INVALID_GROW_RESULT
        );
        assert_eq!(
            graph[id].errors(&ctx.data),
            [
                "> Item \"seed\" cant be planted!",
                "> Growth result for item \"seed\" doesnt match preset!"
            ]
        );
        assert_eq!(
            graph.error_resolutions(id),
            [Resolution::DeleteNode, Resolution::UpdatePlantResult]
        );
        // Plant nodes never have the warning state.
        assert!(graph[id].warnings(&ctx.data).is_empty());
    }

    #[test]
    fn missing_seed_process_and_quality() {
        let (mut ctx, seed, tree) = orchard();
        let mut graph = ctx.graph();
        let id = graph
            .create_plant_node(&ctx.data, tree, ctx.quality, Point::default())
            .unwrap();
        ctx.data[seed.item].is_missing = true;
        ctx.data[tree].is_missing = true;
        ctx.data[ctx.quality].is_missing = true;
        graph.update_node_states(&ctx.data, false);

        assert_eq!(
            graph[id].errors(&ctx.data),
            [
                "> Item \"seed\" doesnt exist in preset!",
                "> Growth process for item \"seed\" doesnt exist in preset!",
                "> Quality \"Normal\" doesnt exist in preset!",
            ]
        );
        assert_eq!(graph.error_resolutions(id), [Resolution::DeleteNode]);
    }

    #[test]
    fn updating_the_plant_result_drops_links_for_items_it_no_longer_makes() {
        let (mut ctx, seed, tree) = orchard();
        let (fruit, wood) = (ctx.item("fruit"), ctx.item("wood"));
        let mut other = PlantProcess::new("tree-2");
        other.seed = Some(seed.item);
        other.add_product(fruit.item, 1.0);
        let other = ctx.data.insert_plant_process(other);

        let mut graph = ctx.graph();
        let id = graph
            .create_plant_node(&ctx.data, tree, ctx.quality, Point::default())
            .unwrap();
        for item in [fruit, wood] {
            let consumer = graph.create_consumer_node(&ctx.data, item, Point::default());
            graph.create_link(&ctx.data, id, consumer, item).unwrap();
        }

        ctx.data[seed.item].plant_result = Some(other);
        graph.update_node_states(&ctx.data, false);
        assert_eq!(graph.error_resolutions(id), [Resolution::UpdatePlantResult]);

        graph
            .apply_resolution(&ctx.data, id, Resolution::UpdatePlantResult)
            .unwrap();
        let node = plant_node(graph[id].kind());
        assert_eq!(node.plant_process(), other);
        assert_eq!(node.outputs(), [fruit]);
        assert_eq!(node.output_rate_for(fruit), Some(1.0));
        assert_eq!(graph.links().count(), 1);
        assert!(graph.error_resolutions(id).is_empty());
    }
}
