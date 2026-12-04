//! Mutations that need more than one object.

use std::collections::HashSet;

use super::DataCache;
use crate::model::{
    DataObject, EntityId, FRange, GroupId, Ingredient, ItemId, ModuleId, Product, QualityId, RecipeId, SubgroupId,
};

impl DataCache {
    /// Adds to the recipe only (not to the item's consumption list). Repeated items sum their
    /// amounts and keep the first temperature range. NaN bounds of a fluid become infinite.
    pub fn recipe_add_ingredient(
        &mut self,
        recipe: RecipeId,
        item: ItemId,
        amount: f64,
        min_temperature: f64,
        max_temperature: f64,
    ) {
        let is_fluid = self[item].is_fluid();
        let ingredients = &mut self[recipe].ingredients;
        if let Some(existing) = ingredients.iter_mut().find(|i| i.item == item) {
            existing.amount += amount;
            return;
        }
        let bound = |value: f64, open: f64| if is_fluid && value.is_nan() { open } else { value };
        ingredients.push(Ingredient {
            item,
            amount,
            temperature: FRange::new(
                bound(min_temperature, f64::NEG_INFINITY),
                bound(max_temperature, f64::INFINITY),
            ),
        });
    }

    /// Adds to the recipe only (not to the item's production list). Repeated items sum their
    /// amounts and keep the first temperature. A NaN temperature of a fluid is its default.
    pub fn recipe_add_product(
        &mut self,
        recipe: RecipeId,
        item: ItemId,
        amount: f64,
        productivity_amount: f64,
        temperature: f64,
    ) {
        let temperature = match &self[item].fluid {
            Some(fluid) if temperature.is_nan() => fluid.default_temperature,
            _ => temperature,
        };
        let products = &mut self[recipe].products;
        if let Some(existing) = products.iter_mut().find(|p| p.item == item) {
            existing.amount += amount;
            existing.productivity_amount += productivity_amount;
            return;
        }
        products.push(Product {
            item,
            amount,
            productivity_amount,
            temperature,
        });
    }

    /// Links both directions. `assembler` must not be a beacon.
    pub fn link_recipe_assembler(&mut self, recipe: RecipeId, assembler: EntityId) {
        if let Some(data) = self[assembler].assembler_mut() {
            data.recipes.insert(recipe);
            self[recipe].assemblers.insert(assembler);
        }
    }

    pub fn sort_group_subgroups(&mut self, group: GroupId) {
        let mut subgroups = std::mem::take(&mut self[group].subgroups);
        subgroups.sort_by(|&a, &b| self[a].base().compare_order(self[b].base()));
        self[group].subgroups = subgroups;
    }

    /// Sorts the recipes and items of a subgroup by their order strings.
    pub fn sort_subgroup_contents(&mut self, subgroup: SubgroupId) {
        let mut recipes = std::mem::take(&mut self[subgroup].recipes);
        recipes.sort_by(|&a, &b| self[a].base().compare_order(self[b].base()));
        let mut items = std::mem::take(&mut self[subgroup].items);
        items.sort_by(|&a, &b| self[a].base().compare_order(self[b].base()));
        self[subgroup].recipes = recipes;
        self[subgroup].items = items;
    }

    pub fn update_module_availabilities(&mut self, module: ModuleId) {
        let enabled = self[module].recipes.iter().filter(|&r| self[r].enabled()).collect();
        self[module].available_recipes = Some(enabled);
    }

    /// `start` and its successors, ending before a repeat if the chain is cyclic.
    pub fn quality_chain(&self, start: QualityId) -> impl Iterator<Item = QualityId> + '_ {
        let mut seen = HashSet::new();
        let chain = std::iter::successors(Some(start), move |&q| self[q].next);
        chain.take_while(move |&q| seen.insert(q))
    }

    /// Raises `quality_max_chain_length` to the longest chain among the loaded qualities.
    pub fn update_quality_max_chain_length(&mut self) {
        let longest = self.qualities().values().map(|&q| self.rolled_chain_length(q)).max();
        self.quality_max_chain_length = self.quality_max_chain_length.max(longest.unwrap_or(0));
    }

    /// Qualities reachable from `start` by rolling: a link with probability 0 ends the chain.
    fn rolled_chain_length(&self, start: QualityId) -> u32 {
        let mut length = 0;
        for quality in self.quality_chain(start) {
            length += 1;
            if self[quality].next_probability == 0.0 {
                break;
            }
        }
        length
    }
}
