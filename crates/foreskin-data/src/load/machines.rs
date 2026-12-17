//! Entities whose recipes depend on the entity: miners, pumps, boilers, generators and
//! reactors (`EntityDataLoader.cs`).

use std::collections::HashSet;

use serde_json::Value;

use super::recipes::extraction_recipe_name;
use super::{Loader, Result, json};
use crate::model::{DataCache, DataObject, EntityId, Icon, ItemId, Recipe, RecipeId, Rgb, fluid_limits, graphics};

/// A temperature as .NET writes it in invariant recipe names.
pub(super) fn invariant_number(value: f64) -> String {
    if value == f64::INFINITY {
        "Infinity".to_string()
    } else if value == f64::NEG_INFINITY {
        "-Infinity".to_string()
    } else {
        value.to_string()
    }
}

pub(super) fn boiler_recipe_name(ingredient: &str, product: &str, temperature: f64) -> String {
    format!("§§r:b:{ingredient}:{product}:{}", invariant_number(temperature))
}

pub(super) fn generator_recipe_name(ingredient: &str, min: f64, max: f64) -> String {
    format!("§§r:g:{ingredient}:{}>{}", invariant_number(min), invariant_number(max))
}

/// Whether the entity's fluid boxes can take the recipe's fluids.
fn fits_pipes(cache: &DataCache, recipe: RecipeId, node: &Value) -> bool {
    let pipes = |key| i64::from(json::int(node, key).unwrap_or(0));
    let filters = |key| json::strings(node, key).collect::<HashSet<String>>();
    let (mut in_pipes, mut out_pipes, mut io_pipes) = (pipes("in_pipes"), pipes("out_pipes"), pipes("io_pipes"));
    let (mut in_filters, mut out_filters) = (filters("in_pipe_filters"), filters("out_pipe_filters"));
    let mut io_filters = filters("io_pipe_filters");

    // Each fluid takes a pipe filtered for it if there is one; the rest need unfiltered pipes.
    let unfiltered = |items: Vec<ItemId>,
                      own: &mut HashSet<String>,
                      own_pipes: &mut i64,
                      io: &mut HashSet<String>,
                      io_pipes: &mut i64| {
        let mut count = 0;
        for item in items {
            if !cache[item].is_fluid() {
                continue;
            }
            let name = cache[item].name();
            if own.remove(name) {
                *own_pipes -= 1;
            } else if io.remove(name) {
                *io_pipes -= 1;
            } else {
                count += 1;
            }
        }
        count
    };
    let ingredients = cache[recipe].ingredients.iter().map(|i| i.item).collect();
    let in_count: i64 = unfiltered(
        ingredients,
        &mut in_filters,
        &mut in_pipes,
        &mut io_filters,
        &mut io_pipes,
    );
    let products = cache[recipe].products.iter().map(|p| p.item).collect();
    let out_count: i64 = unfiltered(
        products,
        &mut out_filters,
        &mut out_pipes,
        &mut io_filters,
        &mut io_pipes,
    );

    // Filtered pipes that stayed unused are of no help.
    in_pipes -= in_filters.len() as i64;
    io_pipes -= io_filters.len() as i64;
    out_pipes -= out_filters.len() as i64;

    in_count - in_pipes <= io_pipes
        && out_count - out_pipes <= io_pipes
        && in_count + out_count <= in_pipes + out_pipes + io_pipes
}

impl Loader<'_> {
    /// A recipe unlocks with whatever unlocks the items placing its machine.
    pub(super) fn link_entity_technologies(&mut self, entity: EntityId, recipe: RecipeId) {
        let items = &self.cache[entity].associated_items;
        if items.is_empty() {
            let start = self.cache.starting_tech();
            self.unlock_recipe(start, recipe);
            return;
        }
        let technologies: Vec<_> = items
            .iter()
            .flat_map(|&item| self.cache[item].production_recipes.iter())
            .flat_map(|placing| self.cache[placing].unlock_technologies.iter())
            .collect();
        for technology in technologies {
            self.unlock_recipe(technology, recipe);
        }
    }

    fn add_machine_recipe(&mut self, entity: EntityId, recipe: RecipeId) {
        self.link_entity_technologies(entity, recipe);
        self.cache.link_recipe_assembler(recipe, entity);
    }

    pub(super) fn process_miner(&mut self, node: &Value, miner: EntityId) {
        for category in json::strings(node, "resource_categories") {
            let recipes = self.session.resource_categories.get(&category).cloned();
            for recipe in recipes.unwrap_or_default() {
                if fits_pipes(self.cache, recipe, node) {
                    self.add_machine_recipe(miner, recipe);
                }
            }
        }
    }

    /// A pump filtered to one fluid gets that fluid's extraction; others get all water tiles.
    pub(super) fn process_offshore_pump(&mut self, node: &Value, pump: EntityId, water: &[RecipeId]) -> Result<bool> {
        let Some(filter) = json::strings(node, "out_pipe_filters").next() else {
            for &recipe in water {
                self.add_machine_recipe(pump, recipe);
            }
            return Ok(true);
        };
        let name = extraction_recipe_name(&filter);
        if let Some(&recipe) = self.cache.recipes().get(&name) {
            self.add_machine_recipe(pump, recipe);
            return Ok(true);
        }
        let Some(&fluid) = self.cache.items().get(&filter) else {
            return Ok(false);
        };
        let item = &self.cache[fluid];
        let mut recipe = Recipe::new(
            name,
            format!("{} Extraction", item.friendly_name()),
            self.cache.helpers().extraction_fluids,
            item.name(),
        );
        recipe.time = 1.0;
        let id = self.cache.add_recipe(recipe);
        self.add_product(id, fluid, 60.0, 60.0, f64::NAN);
        self.use_product_icon(id);
        self.register_recipe(id);
        // C# quirk: the pump that caused the recipe is not linked to it.
        Ok(true)
    }

    /// A boiler turns its ingredient at default temperature into the product at the target
    /// temperature; its speed makes the recipe a fixed 60 units per second.
    pub(super) fn process_boiler(&mut self, node: &Value, boiler: EntityId) -> Result<bool> {
        let (Some(ingredient_name), Some(product_name)) = (
            json::string(node, "fluid_ingredient"),
            json::string(node, "fluid_product"),
        ) else {
            return Ok(false);
        };
        let ingredient = self.require_fluid(&ingredient_name)?;
        let product = self.require_fluid(&product_name)?;
        let temperature = json::double(node, "target_temperature").unwrap_or(0.0);
        let heat_capacity = |item: ItemId| {
            self.cache[item]
                .fluid
                .as_ref()
                .map_or(0.0, |f| f.specific_heat_capacity)
        };
        let (ingredient_capacity, product_capacity) = (heat_capacity(ingredient), heat_capacity(product));
        let default_temperature = self.default_temperature(ingredient)?;

        for quality in self.quality_ids() {
            let speed = if ingredient_capacity == 0.0 {
                0.0
            } else {
                self.cache.energy_consumption(boiler, quality)
                    / ((temperature - default_temperature) * ingredient_capacity * 60.0)
            };
            self.cache[boiler].speeds.insert(quality, speed);
        }

        let (ingredient_name, ingredient_label) = self.names(ingredient);
        let (product_name, product_label) = self.names(product);
        let name = boiler_recipe_name(&ingredient_name, &product_name, temperature);
        let recipe = match self.cache.recipes().get(&name) {
            Some(&recipe) => recipe,
            None => {
                let degrees = temperature.round();
                let friendly_name = if ingredient == product {
                    format!("{ingredient_label} boiling to {degrees:.0}°c")
                } else {
                    format!("{ingredient_label} boiling to {degrees:.0}°c {product_label}")
                };
                let mut recipe = Recipe::new(name.as_str(), friendly_name, self.cache.helpers().energy_boiling, &name);
                let color = self.cache[product].base.average_color;
                recipe.base.set_icon_and_color(
                    self.combined_icon(ingredient, self.cache[product].base.icon.clone(), true),
                    color,
                );
                recipe.time = 1.0;
                let id = self.cache.add_recipe(recipe);
                self.add_ingredient(id, ingredient, 60.0, f64::NAN, f64::NAN);
                let amount = 60.0 * ingredient_capacity / product_capacity;
                self.add_product(id, product, amount, amount, temperature);
                self.link_all_modules(id);
                self.register_recipe(id);
                id
            }
        };
        self.add_machine_recipe(boiler, recipe);
        Ok(true)
    }

    /// Consumes a hot fluid to make electricity. The real output depends on the temperature
    /// supplied, which the graph works out.
    pub(super) fn process_generator(&mut self, node: &Value, generator: EntityId) -> Result<bool> {
        let Some(ingredient_name) = json::string(node, "fluid_ingredient") else {
            return Ok(false);
        };
        let ingredient = self.require_fluid(&ingredient_name)?;
        let base_speed = json::double(node, "fluid_usage_per_sec").unwrap_or(0.0) / 60.0;
        let base_production = json::double(node, "max_power_output").unwrap_or(0.0);
        for quality in self.quality_ids() {
            let speed = base_speed * self.cache[generator].energy_production(quality) / base_production;
            self.cache[generator].speeds.insert(quality, speed);
        }
        self.cache[generator].operation_temperature = json::double(node, "full_power_temperature").unwrap_or(0.0);

        let default_temperature = self.default_temperature(ingredient)?;
        let mut min = json::double(node, "minimum_temperature").unwrap_or(f64::NAN);
        let mut max = json::double(node, "maximum_temperature").unwrap_or(f64::NAN);
        if min < default_temperature {
            min = default_temperature;
        }
        if max > fluid_limits::MAX_TEMP {
            max = f64::NAN;
        }

        let (ingredient_name, ingredient_label) = self.names(ingredient);
        let name = generator_recipe_name(&ingredient_name, min, max);
        let recipe = match self.cache.recipes().get(&name) {
            Some(&recipe) => recipe,
            None => {
                let mut recipe = Recipe::new(
                    name.as_str(),
                    format!("{ingredient_label} to Electricity"),
                    self.cache.helpers().energy_heat,
                    &name,
                );
                let color: Rgb = self.cache[ingredient].base.average_color;
                let icon = self.combined_icon(ingredient, Icon::Graphic(graphics::ELECTRICITY), false);
                recipe.base.set_icon_and_color(icon, color);
                recipe.time = 1.0;
                let id = self.cache.add_recipe(recipe);
                // NaN bounds of a fluid become infinite.
                self.add_ingredient(id, ingredient, 60.0, min, max);
                self.link_all_modules(id);
                self.register_recipe(id);
                id
            }
        };
        self.add_machine_recipe(generator, recipe);
        Ok(true)
    }

    fn names(&self, item: ItemId) -> (String, String) {
        let item = &self.cache[item];
        (item.name().to_string(), item.friendly_name().to_string())
    }

    fn combined_icon(&self, first: ItemId, second: Icon, diagonal_slice: bool) -> Icon {
        Icon::Combined {
            first: Box::new(self.cache[first].base.icon.clone()),
            second: Box::new(second),
            diagonal_slice,
        }
    }

    /// Burns fuel for electricity.
    pub(super) fn process_burner_generator(&mut self, generator: EntityId) {
        let recipe = self.cache.helpers().burner_recipe;
        self.cache.link_recipe_assembler(recipe, generator);
        self.link_entity_technologies(generator, recipe);
        for quality in self.quality_ids() {
            // The recipe is empty, so the speed is irrelevant.
            self.cache[generator].speeds.insert(quality, 1.0);
        }
    }

    pub(super) fn process_reactor(&mut self, node: &Value, reactor: EntityId) {
        self.cache[reactor].neighbour_bonus = json::double(node, "neighbour_bonus").unwrap_or(0.0);
        let helpers = *self.cache.helpers();
        self.cache.link_recipe_assembler(helpers.heat_recipe, reactor);
        self.link_entity_technologies(reactor, helpers.heat_recipe);
        for quality in self.quality_ids() {
            // MJ of heat per second.
            let speed = self.cache.energy_consumption(reactor, quality) / self.cache[helpers.heat_item].fuel_value;
            self.cache[reactor].speeds.insert(quality, speed);
        }
    }
}
