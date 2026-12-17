//! `PresetProcessor.TestPreset`: a light read of a preset (names, recipe and planting amounts)
//! to see what a graph would miss in it. Changes to the export layout must be mirrored here.

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use super::machines::{boiler_recipe_name, generator_recipe_name};
use super::recipes::extraction_recipe_name;
use super::rockets::silo_plans;
use super::{Preset, Result, invalid, json, prep_preset};
use crate::model::{NameMap, PlantShort, PresetErrorPackage, RecipeShort};

type Amounts = Vec<(String, f64)>;

/// Adds to the amount of `name`.
fn accumulate(amounts: &mut Amounts, name: String, amount: f64) {
    match amounts.iter_mut().find(|(n, _)| *n == name) {
        Some((_, total)) => *total += amount,
        None => amounts.push((name, amount)),
    }
}

/// Sums the positive amounts of the entries of an array property.
fn positive_amounts(node: &Value, key: &str) -> Amounts {
    let mut amounts = Amounts::new();
    for entry in json::array(node, key) {
        let amount = json::double(entry, "amount").unwrap_or(0.0);
        if amount > 0.0
            && let Some(name) = json::string(entry, "name")
        {
            accumulate(&mut amounts, name, amount);
        }
    }
    amounts
}

fn add_new<V>(map: &mut HashMap<String, V>, name: &str, value: V) -> Result<()> {
    match map.insert(name.to_string(), value) {
        None => Ok(()),
        Some(_) => Err(invalid(format!("duplicate name \"{name}\""))),
    }
}

/// What the preset offers, as far as saves refer to it.
#[derive(Default)]
struct Contents {
    mods: NameMap<String>,
    items: HashSet<String>,
    entities: HashSet<String>,
    qualities: HashSet<String>,
    recipes: HashMap<String, RecipeShort>,
    plants: HashMap<String, PlantShort>,
}

impl Contents {
    fn read(data: &Value) -> Result<Self> {
        let mut contents = Self::default();
        contents.add_built_ins();
        contents.read_names(data)?;
        contents.read_recipes(data)?;
        contents.read_entity_recipes(data);
        contents.read_rocket_launches(data)?;
        Ok(contents)
    }

    fn add_built_ins(&mut self) {
        self.items.insert("§§i:heat".to_string());
        let mut heat = RecipeShort::new("§§r:h:heat-generation");
        heat.products.push(("§§i:heat".to_string(), 1.0));
        for recipe in [heat, RecipeShort::new("§§r:h:burner-electicity")] {
            self.recipes.insert(recipe.name.clone(), recipe);
        }
        for name in ["§§a:player-assembler", "§§a:rocket-assembler"] {
            self.entities.insert(name.to_string());
        }
    }

    fn read_names(&mut self, data: &Value) -> Result<()> {
        for node in json::array(data, "mods") {
            if let (Some(name), Some(version)) = (json::string(node, "name"), json::string(node, "version")) {
                super::ensure_new(&self.mods, &name)?;
                self.mods.insert(name, version);
            }
        }
        for node in json::array(data, "items") {
            let Some(name) = json::string(node, "name") else {
                continue;
            };
            if json::get(node, "plant_results").is_some() {
                let mut plant = PlantShort::new(name.as_str());
                plant.products = positive_amounts(node, "plant_results");
                add_new(&mut self.plants, &name, plant)?;
            }
            self.items.insert(name);
        }
        let names = |key| json::array(data, key).filter_map(|node| json::string(node, "name"));
        self.items.extend(names("fluids"));
        self.entities.extend(names("entities"));
        self.qualities.extend(names("qualities"));
        Ok(())
    }

    fn read_recipes(&mut self, data: &Value) -> Result<()> {
        for node in json::array(data, "recipes") {
            let Some(name) = json::string(node, "name") else {
                continue;
            };
            let mut recipe = RecipeShort::new(name.as_str());
            recipe.ingredients = positive_amounts(node, "ingredients");
            recipe.products = positive_amounts(node, "products");
            add_new(&mut self.recipes, &name, recipe)?;
        }
        // `water_resources` are offshore pump fluids, not listed under `resources`.
        for key in ["resources", "water_resources"] {
            for node in json::array(data, key) {
                self.read_extraction_recipe(node)?;
            }
        }
        Ok(())
    }

    fn read_extraction_recipe(&mut self, node: &Value) -> Result<()> {
        let Some(name) = json::string(node, "name") else {
            return Ok(());
        };
        let name = extraction_recipe_name(&name);
        let mut recipe = RecipeShort::new(name.as_str());
        recipe.products = positive_amounts(node, "products");
        if recipe.products.is_empty() {
            return Ok(());
        }
        if let (Some(fluid), Some(amount)) = (json::string(node, "required_fluid"), json::double(node, "fluid_amount"))
            && amount != 0.0
        {
            recipe.ingredients.push((fluid, amount));
        }
        add_new(&mut self.recipes, &name, recipe)
    }

    /// Boilers and generators, which become recipes.
    fn read_entity_recipes(&mut self, data: &Value) {
        let heat_capacity = |fluid: &str| {
            let node = json::array(data, "fluids").find(|n| json::string(n, "name").as_deref() == Some(fluid));
            node.and_then(|n| json::double(n, "heat_capacity")).unwrap_or(0.0)
        };
        for node in json::array(data, "entities") {
            let Some(ingredient) = json::string(node, "fluid_ingredient") else {
                continue;
            };
            let recipe = match json::string(node, "type").as_deref() {
                Some("boiler") => {
                    let Some(product) = json::string(node, "fluid_product") else {
                        continue;
                    };
                    let temperature = json::double(node, "target_temperature").unwrap_or(0.0);
                    let mut recipe = RecipeShort::new(boiler_recipe_name(&ingredient, &product, temperature));
                    let product_capacity = heat_capacity(&product);
                    let quantity = if product_capacity > 0.0 {
                        60.0 * heat_capacity(&ingredient) / product_capacity
                    } else {
                        60.0
                    };
                    recipe.ingredients.push((ingredient, 60.0));
                    recipe.products.push((product, quantity));
                    recipe
                }
                Some("generator") => {
                    // Unlike the full load, the temperatures are not clamped here.
                    let min = json::double(node, "minimum_temperature").unwrap_or(f64::NAN);
                    let max = json::double(node, "maximum_temperature").unwrap_or(f64::NAN);
                    let mut recipe = RecipeShort::new(generator_recipe_name(&ingredient, min, max));
                    recipe.ingredients.push((ingredient, 60.0));
                    recipe
                }
                _ => continue,
            };
            self.recipes.entry(recipe.name.clone()).or_insert(recipe);
        }
    }

    fn read_rocket_launches(&mut self, data: &Value) -> Result<()> {
        let silos = silo_plans(data);
        for silo in silos.iter().filter(|silo| !silo.is_base()) {
            self.entities.insert(silo.assembler_name());
        }
        if silos.is_empty() {
            return Ok(());
        }
        let launchable = json::array(data, "items")
            .chain(json::array(data, "fluids"))
            .filter(|n| json::get(n, "rocket_launch_products").is_some());
        for node in launchable {
            let Some(name) = json::string(node, "name") else {
                continue;
            };
            let products: Vec<(String, f64)> = json::array(node, "rocket_launch_products")
                .filter_map(|p| Some((json::string(p, "name")?, json::double(p, "amount")?)))
                .filter(|&(_, amount)| amount != 0.0)
                .collect();

            let mut input_size = f64::from(json::int(node, "stack_size").unwrap_or(0));
            for (product, amount) in &products {
                let item = json::array(data, "items").find(|n| json::string(n, "name").as_ref() == Some(product));
                let stack_size = f64::from(item.and_then(|n| json::int(n, "stack_size")).unwrap_or(1));
                if input_size * amount > stack_size {
                    input_size = f64::max(1.0, (stack_size / amount).floor());
                }
            }
            let mut launched: Vec<(String, f64)> = Vec::new();
            for (product, amount) in products {
                if launched.iter().any(|(n, _)| *n == product) {
                    return Err(invalid(format!("duplicate launch product of \"{name}\"")));
                }
                launched.push((product, amount * input_size));
            }
            for silo in &silos {
                let recipe_name = silo.recipe_name(&name);
                let mut recipe = RecipeShort::new(recipe_name.as_str());
                recipe.products = launched.clone();
                recipe.ingredients.push((name.clone(), input_size));
                recipe.ingredients.push((silo.part.clone(), silo.parts));
                add_new(&mut self.recipes, &recipe_name, recipe)?;
            }
        }
        Ok(())
    }
}

/// Compares what a graph uses (mods, items, qualities, recipes, planting) with a preset.
pub fn test_preset(
    preset: &Preset,
    mods: &NameMap<String>,
    items: &[String],
    qualities: &[String],
    recipes: &[RecipeShort],
    plants: &[PlantShort],
) -> Result<PresetErrorPackage> {
    let contents = Contents::read(&prep_preset(preset)?)?;
    let mut errors = PresetErrorPackage::new(crate::model::Preset {
        name: preset.name.clone(),
        is_currently_selected: false,
        is_default_preset: false,
    });

    for (name, version) in mods.iter() {
        errors.required_mods.push(format!("{name}|{version}"));
        match contents.mods.get(name) {
            None => errors.missing_mods.push(format!("{name}|{version}")),
            Some(found) if found != version => errors.wrong_version_mods.push(format!("{name}|{version}|{found}")),
            Some(_) => {}
        }
    }
    for (name, version) in contents.mods.iter() {
        if !mods.contains_key(name) {
            errors.added_mods.push(format!("{name}|{version}"));
        }
    }

    for item in items {
        errors.required_items.push(item.clone());
        if !contents.items.contains(item) {
            errors.missing_items.push(item.clone());
        }
    }

    for recipe in recipes {
        let name = recipe.name.clone();
        errors.required_recipes.push(name.clone());
        let found = contents.recipes.get(&recipe.name);
        if recipe.is_missing {
            if found == Some(recipe) {
                errors.valid_missing_recipes.push(name);
            } else {
                errors.incorrect_recipes.push(name);
            }
        } else {
            match found {
                None => errors.missing_recipes.push(name),
                Some(found) if found != recipe => errors.incorrect_recipes.push(name),
                Some(_) => {}
            }
        }
    }

    for plant in plants {
        let name = plant.name.clone();
        errors.required_planting.push(name.clone());
        let found = contents.plants.get(&plant.name);
        if plant.is_missing {
            if found == Some(plant) {
                errors.valid_missing_planting.push(name);
            } else {
                errors.incorrect_planting.push(name);
            }
        } else {
            match found {
                None => errors.missing_planting.push(name),
                Some(found) if found != plant => errors.incorrect_planting.push(name),
                Some(_) => {}
            }
        }
    }

    for quality in qualities {
        errors.required_qualities.push(quality.clone());
        if !contents.qualities.contains(quality) {
            errors.missing_qualities.push(quality.clone());
        }
    }
    Ok(errors)
}
