//! Derived properties that follow references between objects.

use super::DataCache;
use crate::model::{DataObject, EntityId, ItemId, ModuleId, PlantProcessId, QualityId, RecipeId};

impl DataCache {
    /// Forced by `available_override`, or some associated item has an available recipe.
    pub fn is_entity_available(&self, entity: EntityId) -> bool {
        let entity = &self[entity];
        entity.available_override
            || entity
                .associated_items
                .iter()
                .any(|&item| self[item].production_recipes.iter().any(|r| self[r].available))
    }

    /// The item with the module's name.
    pub fn module_associated_item(&self, module: ModuleId) -> Option<ItemId> {
        self.items().get(self[module].name()).copied()
    }

    /// That of the associated item; false without one (C# throws).
    pub fn is_module_available(&self, module: ModuleId) -> bool {
        self.module_associated_item(module)
            .is_some_and(|item| self[item].available)
    }

    /// Watts; 1000 when unknown. Beacons are further scaled by the quality's power multiplier.
    pub fn energy_consumption(&self, entity: EntityId, quality: QualityId) -> f64 {
        let entity = &self[entity];
        let base = entity.energy_consumptions.get(&quality).copied().unwrap_or(1000.0);
        if entity.beacon().is_some() {
            self[quality].beacon_power_multiplier * base
        } else {
            base
        }
    }

    /// Fuel units per second at full load. Pass NaN when the fuel temperature is unknown.
    /// Any invalid request returns 0.01 so the solver survives; the node reports the problem.
    pub fn base_fuel_consumption_rate(
        &self,
        entity_id: EntityId,
        fuel: Option<ItemId>,
        quality: QualityId,
        temperature: f64,
    ) -> f64 {
        const FALLBACK: f64 = 0.01;
        let entity = &self[entity_id];
        if entity.is_missing || !entity.is_burner() {
            return FALLBACK;
        }
        let Some(fuel) = fuel.filter(|&f| entity.fuels.contains(f)) else {
            return FALLBACK;
        };
        let consumption = self.energy_consumption(entity_id, quality);
        let fuel = &self[fuel];
        if !entity.is_temperature_fluid_burner {
            return consumption / (fuel.fuel_value * entity.consumption_effectivity);
        }
        match &fuel.fluid {
            Some(fluid)
                if !temperature.is_nan()
                    && temperature > fluid.default_temperature
                    && fluid.specific_heat_capacity > 0.0 =>
            {
                consumption
                    / ((temperature - fluid.default_temperature)
                        * fluid.specific_heat_capacity
                        * entity.consumption_effectivity)
            }
            _ => FALLBACK,
        }
    }

    /// Item name, with the accepted range for temperature dependent fluid ingredients.
    pub fn ingredient_friendly_name(&self, recipe: RecipeId, item: ItemId) -> String {
        let object = &self[item];
        match (self[recipe].ingredient(item), &object.fluid) {
            (Some(ingredient), Some(fluid)) if fluid.is_temperature_dependent => {
                object.temperature_range_friendly_name(ingredient.temperature)
            }
            _ => object.friendly_name().to_string(),
        }
    }

    /// Item name, with the temperature for fluid products where it matters.
    pub fn product_friendly_name(&self, recipe: RecipeId, item: ItemId) -> String {
        let object = &self[item];
        match (self[recipe].product(item), &object.fluid) {
            (Some(product), Some(fluid))
                if fluid.is_temperature_dependent || fluid.default_temperature != product.temperature =>
            {
                object.temperature_friendly_name(product.temperature)
            }
            _ => object.friendly_name().to_string(),
        }
    }

    /// Whether `provider` outputs `item` at a temperature `consumer` accepts.
    pub fn test_ingredient_connection(&self, consumer: RecipeId, provider: RecipeId, item: ItemId) -> bool {
        match (self[consumer].ingredient(item), self[provider].product(item)) {
            (Some(ingredient), Some(product)) => ingredient.temperature.contains(product.temperature),
            _ => false,
        }
    }

    /// C# data object equality for items, usable across caches: same class and name.
    fn same_item(&self, item: ItemId, other: &DataCache, other_item: ItemId) -> bool {
        let (a, b) = (&self[item], &other[other_item]);
        a.is_fluid() == b.is_fluid() && a.name() == b.name()
    }

    /// C# `RecipeNaInPrComparer`: same name, ingredient items and product items.
    pub fn recipes_match_names(&self, recipe: RecipeId, other: &DataCache, other_recipe: RecipeId) -> bool {
        let (a, b) = (&self[recipe], &other[other_recipe]);
        a.name() == b.name()
            && a.ingredients.len() == b.ingredients.len()
            && a.products.len() == b.products.len()
            && a.ingredients
                .iter()
                .all(|x| b.ingredients.iter().any(|y| self.same_item(x.item, other, y.item)))
            && a.products
                .iter()
                .all(|x| b.products.iter().any(|y| self.same_item(x.item, other, y.item)))
    }

    /// C# `PlantNaInPrComparer`: same name, seed and product items. As in C#, seeds are
    /// compared by identity, so across caches only seedless processes can match.
    pub fn plant_processes_match_names(
        &self,
        plant: PlantProcessId,
        other: &DataCache,
        other_plant: PlantProcessId,
    ) -> bool {
        let same_cache = std::ptr::eq(self, other);
        if same_cache && plant == other_plant {
            return true;
        }
        let (a, b) = (&self[plant], &other[other_plant]);
        let same_seed = match (a.seed, b.seed) {
            (None, None) => true,
            (Some(x), Some(y)) => same_cache && x == y,
            _ => false,
        };
        a.name() == b.name()
            && a.products.len() == b.products.len()
            && same_seed
            && a.products
                .iter()
                .all(|&(x, _)| b.products.iter().any(|&(y, _)| self.same_item(x, other, y)))
    }
}
