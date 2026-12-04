//! Crafting, extraction and rocket launch recipes (`PresetDataLoader.cs`).

use serde_json::Value;

use super::{Loader, Result, ensure_new, json};
use crate::model::{DataObject, ItemId, Module, ModuleId, Recipe, RecipeId, Rgb, fluid_limits};

pub(super) fn extraction_recipe_name(name: &str) -> String {
    format!("§§r:e:{name}")
}

/// `allowed_effects` of a recipe or entity. A module fits when each effect it has in the
/// beneficial direction is allowed.
#[derive(Debug, Clone, Copy)]
pub(super) struct AllowedEffects {
    pub consumption: bool,
    pub speed: bool,
    pub productivity: bool,
    pub pollution: bool,
    pub quality: bool,
}

impl AllowedEffects {
    pub fn read(node: &Value) -> Option<Self> {
        let effects = json::get(node, "allowed_effects")?;
        let allowed = |key| json::boolean(effects, key) == Some(true);
        Some(Self {
            consumption: allowed("consumption"),
            speed: allowed("speed"),
            productivity: allowed("productivity"),
            pollution: allowed("pollution"),
            quality: allowed("quality"),
        })
    }

    pub fn permits(&self, module: &Module) -> bool {
        (self.consumption || module.consumption >= 0.0)
            && (self.speed || module.speed <= 0.0)
            && (self.productivity || module.productivity <= 0.0)
            && (self.pollution || module.pollution >= 0.0)
            && (self.quality || module.quality <= 0.0)
    }
}

impl Loader<'_> {
    pub(super) fn module_ids(&self) -> Vec<ModuleId> {
        self.cache.modules().values().copied().collect()
    }

    /// Modules of the node's `allowed_module_categories`, all of them when it lists none.
    pub(super) fn modules_in_allowed_categories(&self, node: &Value) -> Vec<ModuleId> {
        match json::get(node, "allowed_module_categories").and_then(Value::as_object) {
            Some(categories) if !categories.is_empty() => categories
                .keys()
                .filter_map(|category| self.session.module_categories.get(category))
                .flatten()
                .copied()
                .collect(),
            _ => self.module_ids(),
        }
    }

    fn link_assembler_module(&mut self, recipe: RecipeId, module: ModuleId) {
        self.cache[recipe].assembler_modules.insert(module);
        self.cache[module].recipes.insert(recipe);
    }

    /// Generated recipes take every module; the assembler sorts out which ones apply.
    pub(super) fn link_all_modules(&mut self, recipe: RecipeId) {
        for module in self.module_ids() {
            self.link_assembler_module(recipe, module);
        }
    }

    pub(super) fn add_ingredient(&mut self, recipe: RecipeId, item: ItemId, amount: f64, min: f64, max: f64) {
        self.cache.recipe_add_ingredient(recipe, item, amount, min, max);
        self.cache[item].consumption_recipes.insert(recipe);
    }

    pub(super) fn add_product(&mut self, recipe: RecipeId, item: ItemId, amount: f64, p_amount: f64, temperature: f64) {
        self.cache
            .recipe_add_product(recipe, item, amount, p_amount, temperature);
        self.cache[item].production_recipes.insert(recipe);
    }

    /// Lists a created recipe by name.
    pub(super) fn register_recipe(&mut self, recipe: RecipeId) {
        let name = self.cache[recipe].name().to_string();
        self.cache.recipes_mut().insert(name, recipe);
    }

    /// Gives the recipe the picture of its first product.
    pub(super) fn use_product_icon(&mut self, recipe: RecipeId) {
        if let Some(product) = self.cache[recipe].products.first() {
            let base = &self.cache[product.item].base;
            let (icon, color) = (base.icon.clone(), base.average_color);
            self.cache[recipe].base.set_icon_and_color(icon, color);
        }
    }

    pub(super) fn process_recipe(&mut self, node: &Value) -> Result<()> {
        let (Some(name), Some(localised_name), Some(order), Some(category), Some(subgroup)) = (
            json::string(node, "name"),
            json::string(node, "localised_name"),
            json::string(node, "order"),
            json::string(node, "category"),
            self.resolve_subgroup(node),
        ) else {
            return Ok(());
        };
        ensure_new(self.cache.recipes(), &name)?;
        let flag = |key| json::boolean(node, key) == Some(true);
        let mut recipe = Recipe::new(name, localised_name, subgroup, &order);
        recipe.hidden_in_game = flag("hidden");
        recipe.hide_from_player_crafting = flag("hide_from_player_crafting");
        recipe.time = json::double(node, "energy").unwrap_or(0.0);
        recipe.crafting_category_keys = super::recipe_crafting_categories(node, &category);
        self.apply_node_icon(&mut recipe, node);
        recipe.has_productivity_research = flag("prod_research");
        recipe.max_productivity_bonus = json::double(node, "maximum_productivity").unwrap_or(1000.0);
        let categories = recipe.crafting_category_keys.clone();
        let id = self.cache.add_recipe(recipe);

        // "enabled" in an export means: craftable without any research.
        if flag("enabled") {
            let start = self.cache.starting_tech();
            self.unlock_recipe(start, id);
        }
        for category in categories {
            self.session.crafting_categories.entry(category).or_default().push(id);
        }

        for product in json::array(node, "products") {
            let Some(product_name) = json::string(product, "name") else {
                continue;
            };
            let item = self.item(&product_name)?;
            let amount = json::double(product, "amount").unwrap_or(0.0);
            if amount == 0.0 {
                continue;
            }
            let Some(p_amount) = json::double(product, "p_amount") else {
                continue;
            };
            let temperature = if json::string(product, "type").as_deref() == Some("fluid") {
                match json::double(product, "temperature") {
                    Some(temperature) => temperature,
                    None => self.default_temperature(item)?,
                }
            } else {
                f64::NAN
            };
            self.add_product(id, item, amount, p_amount, temperature);
        }

        for ingredient in json::array(node, "ingredients") {
            let Some(ingredient_name) = json::string(ingredient, "name") else {
                continue;
            };
            let item = self.item(&ingredient_name)?;
            let amount = json::double(ingredient, "amount").unwrap_or(0.0);
            if amount == 0.0 {
                continue;
            }
            let is_fluid = json::string(ingredient, "type").as_deref() == Some("fluid");
            let bound = |key| json::double(ingredient, key).filter(|_| is_fluid);
            let mut min = bound("minimum_temperature").unwrap_or(f64::NEG_INFINITY);
            let mut max = bound("maximum_temperature").unwrap_or(f64::INFINITY);
            if min < fluid_limits::MIN_TEMP {
                min = f64::NEG_INFINITY;
            }
            if max > fluid_limits::MAX_TEMP {
                max = f64::INFINITY;
            }
            self.add_ingredient(id, item, amount, min, max);
        }

        if let Some(effects) = AllowedEffects::read(node) {
            let recipe = &mut self.cache[id];
            recipe.allow_consumption_bonus = effects.consumption;
            recipe.allow_speed_bonus = effects.speed;
            recipe.allow_productivity_bonus = effects.productivity;
            recipe.allow_pollution_bonus = effects.pollution;
            recipe.allow_quality_bonus = effects.quality;

            for module in self.module_ids() {
                if effects.permits(&self.cache[module]) {
                    self.cache[id].beacon_modules.insert(module);
                }
            }
            for module in self.modules_in_allowed_categories(node) {
                if effects.permits(&self.cache[module]) {
                    self.link_assembler_module(id, module);
                }
            }
        }

        self.register_recipe(id);
        Ok(())
    }

    /// Mining, pumping and other extraction from `resources` / `water_resources`.
    pub(super) fn process_resource(&mut self, node: &Value) -> Result<()> {
        let first = json::array(node, "products").next();
        let (Some(first), Some(name), Some(localised_name)) =
            (first, json::string(node, "name"), json::string(node, "localised_name"))
        else {
            return Ok(());
        };
        let helpers = *self.cache.helpers();
        let subgroup = if json::string(first, "type").as_deref() == Some("fluid") {
            helpers.extraction_fluids
        } else {
            helpers.extraction_items
        };

        let mut products = Vec::new();
        for product in json::array(node, "products") {
            let Some(&item) = json::string(product, "name").and_then(|n| self.cache.items().get(&n)) else {
                continue;
            };
            let amount = json::double(product, "amount");
            if amount.is_some_and(|a| a <= 0.0) {
                continue;
            }
            products.push((item, amount.unwrap_or(0.0)));
        }
        if products.is_empty() {
            return Ok(());
        }

        let recipe_name = extraction_recipe_name(&name);
        ensure_new(self.cache.recipes(), &recipe_name)?;
        let mut recipe = Recipe::new(recipe_name, format!("{localised_name} Extraction"), subgroup, &name);
        recipe.time = json::double(node, "mining_time").unwrap_or(0.0);
        let id = self.cache.add_recipe(recipe);
        for (item, amount) in products {
            self.add_product(id, item, amount, amount, f64::NAN);
        }

        if let (Some(fluid_name), Some(fluid_amount)) =
            (json::string(node, "required_fluid"), json::double(node, "fluid_amount"))
            && fluid_amount != 0.0
        {
            match self.cache.items().get(&fluid_name).copied() {
                Some(fluid) => {
                    self.add_ingredient(id, fluid, fluid_amount, f64::NAN, f64::NAN);
                    self.session.mining_with_fluid_recipes.push(id);
                }
                None => log::error!(
                    "ProcessResource: required_fluid '{fluid_name}' for resource '{name}' was not found in items — fluid ingredient omitted."
                ),
            }
        }

        self.link_all_modules(id);
        self.use_product_icon(id);
        if let Some(category) = json::string(node, "resource_category") {
            self.session.resource_categories.entry(category).or_default().push(id);
        }
        // Unlocks come from the miners that take the recipe (and from research for fluid mining).
        self.register_recipe(id);
        Ok(())
    }

    pub(super) fn load_rocket_launches(&mut self, data: &Value) -> Result<()> {
        for key in ["items", "fluids"] {
            for node in json::array(data, key) {
                if json::get(node, "rocket_launch_products").is_some() {
                    self.process_rocket_launch(node)?;
                }
            }
        }
        Ok(())
    }

    fn process_rocket_launch(&mut self, node: &Value) -> Result<()> {
        let Some(name) = json::string(node, "name") else {
            return Ok(());
        };
        let part = self.cache.items().get("rocket-part").copied();
        let part_recipe = self.cache.recipes().get("rocket-part").copied();
        let (Some(part), Some(part_recipe), true) =
            (part, part_recipe, self.cache.assemblers().contains_key("rocket-silo"))
        else {
            log::error!("No Rocket silo / rocket part found! launch product for {name} will be ignored.");
            return Ok(());
        };
        let launched = self.item(&name)?;
        let item = &self.cache[launched];
        let (item_name, item_friendly_name) = (item.name().to_string(), item.friendly_name().to_string());
        let mut input_size = f64::from(item.stack_size);

        // The input is cut down so that no product overflows its stack.
        let mut products: Vec<(ItemId, f64, f64)> = Vec::new();
        for product in json::array(node, "rocket_launch_products") {
            let Some(&item) = json::string(product, "name").and_then(|n| self.cache.items().get(&n)) else {
                continue;
            };
            let amount = json::double(product, "amount").unwrap_or(0.0);
            if amount == 0.0 {
                continue;
            }
            let stack_size = f64::from(self.cache[item].stack_size);
            if input_size * amount > stack_size {
                input_size = f64::max(1.0, (stack_size / amount).floor());
            }
            if products.iter().any(|&(other, ..)| other == item) {
                return Err(super::invalid(format!("duplicate launch product of \"{name}\"")));
            }
            let temperature = if json::string(product, "type").as_deref() == Some("fluid") {
                match json::double(product, "temperature") {
                    Some(temperature) => temperature,
                    None => self.default_temperature(item)?,
                }
            } else {
                f64::NAN
            };
            products.push((item, amount, temperature));
        }

        let recipe_name = format!("§§r:rl:launch-{item_name}");
        ensure_new(self.cache.recipes(), &recipe_name)?;
        let mut recipe = Recipe::new(
            recipe_name,
            format!("Rocket Launch: {item_friendly_name}"),
            self.cache.helpers().rocket_launches,
            &item_name,
        );
        recipe.time = 1.0; // placeholder
        let id = self.cache.add_recipe(recipe);

        for (item, amount, temperature) in products {
            let icon = self.cache[item].base.icon.clone();
            self.cache[id].base.set_icon_and_color(icon, Rgb::DARK_GRAY);
            self.add_product(id, item, input_size * amount, 0.0, temperature);
        }
        self.add_ingredient(id, launched, input_size, f64::NAN, f64::NAN);
        self.add_ingredient(id, part, 100.0, f64::NAN, f64::NAN);

        let technologies: Vec<_> = self.cache[part_recipe].unlock_technologies.iter().collect();
        for technology in technologies {
            self.unlock_recipe(technology, id);
        }
        let rocket = self.cache.rocket_assembler();
        self.cache.link_recipe_assembler(id, rocket);
        self.register_recipe(id);
        Ok(())
    }
}
