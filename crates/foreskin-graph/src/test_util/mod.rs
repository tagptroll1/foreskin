//! Hand-built caches and graphs for tests (`ForemanTest/support/{GraphBuilder,
//! TestDataCacheHelper,TestPrototypeFactory}.cs`, `Graph/GraphSessionTestHelper.cs`).

mod builder;

use foreskin_data::model::{
    DataCache, EnergySource, Entity, EntityId, EntityKind, Item, Quality, QualityId, Recipe, RecipeId, Subgroup,
    SubgroupId,
};

use crate::graph::Graph;
use crate::nodes::{NodeId, Point};
use crate::quality::{AssemblerQualityPair, ItemQualityPair, RecipeQualityPair};

pub use builder::{BuiltData, GraphBuilder, NodeSpec, simple_chain};

const TEST_ASSEMBLER: &str = "§§test:assembler";

/// An otherwise empty cache with one quality, `normal`, as the default.
pub struct TestContext {
    pub data: DataCache,
    pub subgroup: SubgroupId,
    pub quality: QualityId,
}

impl TestContext {
    pub fn new() -> Self {
        let mut data = DataCache::new(true);
        let subgroup = data.insert_subgroup(Subgroup::new("§§test:subgroup", "z"));
        let quality = data.insert_quality(Quality::new("normal", "Normal", "a"));
        data.set_default_quality(quality);
        Self {
            data,
            subgroup,
            quality,
        }
    }

    /// An empty graph that builds with the test quality.
    pub fn graph(&self) -> Graph {
        let mut graph = Graph::new();
        graph.default_assembler_quality = Some(self.quality);
        graph
    }

    /// The item of this name, created on first use.
    pub fn item(&mut self, name: &str) -> ItemQualityPair {
        let item = match self.data.items().get(name) {
            Some(&item) => item,
            None => self.data.insert_item(Item::new(name, name, self.subgroup, "z")),
        };
        ItemQualityPair::new(item, self.quality)
    }

    /// The temperature dependent fluid of this name, created on first use.
    pub fn fluid(&mut self, name: &str) -> ItemQualityPair {
        let item = match self.data.items().get(name) {
            Some(&item) => item,
            None => {
                let mut fluid = Item::new_fluid(name, name, self.subgroup, "z");
                if let Some(data) = fluid.fluid.as_mut() {
                    data.is_temperature_dependent = true;
                }
                self.data.insert_item(fluid)
            }
        };
        ItemQualityPair::new(item, self.quality)
    }

    /// The electric assembler of this name, created on first use.
    pub fn assembler(&mut self, name: &str) -> EntityId {
        match self.data.assemblers().get(name) {
            Some(&entity) => entity,
            None => self
                .data
                .insert_entity(Entity::new(name, name, EntityKind::Assembler, EnergySource::Electric)),
        }
    }

    /// A new one second recipe, made in the test assembler, without ingredients or products.
    pub fn recipe(&mut self, name: &str) -> RecipeId {
        let mut recipe = Recipe::new(name, name, self.subgroup, "z");
        recipe.time = 1.0;
        let recipe = self.data.insert_recipe(recipe);
        let assembler = self.assembler(TEST_ASSEMBLER);
        self.data.link_recipe_assembler(recipe, assembler);
        recipe
    }

    /// A recipe node using the test assembler. Add ingredients and products first.
    pub fn recipe_node(&mut self, graph: &mut Graph, recipe: RecipeId, location: Point) -> NodeId {
        let assembler = self.assembler(TEST_ASSEMBLER);
        let recipe = RecipeQualityPair::new(recipe, self.quality);
        let assembler = AssemblerQualityPair::new(assembler, self.quality);
        graph.create_recipe_node_with(&self.data, recipe, assembler, location)
    }
}
