//! Placeholder for recipe nodes (`RecipeNode.cs`): only what link checks read. Fuel, modules,
//! productivity, quality outputs, rates and diagnostics are not ported yet.

use foreskin_data::model::{DataCache, EntityId, ItemId};

use crate::quality::{ItemQualityPair, RecipeQualityPair};

#[derive(Debug, Clone)]
pub struct RecipeNode {
    recipe: RecipeQualityPair,
    assembler: EntityId,
    pub(super) inputs: Vec<ItemQualityPair>,
    pub(super) outputs: Vec<ItemQualityPair>,
}

impl RecipeNode {
    /// Inputs and outputs are the recipe's ingredients and products; fluids always have the
    /// default quality.
    pub(crate) fn new(data: &DataCache, recipe: RecipeQualityPair, assembler: EntityId) -> Self {
        let pair = |item: ItemId| {
            let quality = if data[item].is_fluid() {
                data.default_quality()
            } else {
                recipe.quality
            };
            ItemQualityPair::new(item, quality)
        };
        let definition = &data[recipe.recipe];
        Self {
            recipe,
            assembler,
            inputs: definition.ingredients.iter().map(|i| pair(i.item)).collect(),
            outputs: definition.products.iter().map(|p| pair(p.item)).collect(),
        }
    }

    pub fn recipe(&self) -> RecipeQualityPair {
        self.recipe
    }

    /// The selected assembler.
    pub fn assembler(&self) -> EntityId {
        self.assembler
    }
}
