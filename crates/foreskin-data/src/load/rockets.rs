//! Rocket launch recipes, one per launchable item and rocket silo. Foreman 2 only knew the
//! `rocket-silo` with 100 `rocket-part`; mods such as Space Exploration add silos with another
//! part item and parts-per-launch, whose ingredients differ, so each silo gets its own recipe.

use serde_json::Value;

use super::{Loader, Result, ensure_new, invalid, json};
use crate::model::{
    DataObject, EnergySource, Entity, EntityId, EntityKind, Icon, ItemId, ROCKET_ASSEMBLER_PREFIX, Recipe, RecipeId,
    Rgb, graphics,
};

/// The silo whose launch recipes keep the names Foreman and old saves use.
const BASE_SILO: &str = "rocket-silo";
const BASE_PART: &str = "rocket-part";
const DEFAULT_PARTS: f64 = 100.0;

/// What a silo needs per launch, read from the export alone so that the preset comparison
/// (which has no cache) follows the same rule as the loader.
pub(super) struct SiloPlan {
    pub name: String,
    pub part: String,
    pub part_recipe: String,
    /// Whether `part_recipe` is the export's `fixed_recipe` (not the `rocket-part` fallback).
    pub has_fixed: bool,
    pub parts: f64,
}

impl SiloPlan {
    pub fn is_base(&self) -> bool {
        self.name == BASE_SILO
    }

    pub fn assembler_name(&self) -> String {
        if self.is_base() {
            "§§a:rocket-assembler".to_string()
        } else {
            format!("{ROCKET_ASSEMBLER_PREFIX}{}", self.name)
        }
    }

    pub fn recipe_name(&self, item: &str) -> String {
        if self.is_base() {
            format!("§§r:rl:launch-{item}")
        } else {
            format!("§§r:rl:launch-{item}:{}", self.name)
        }
    }
}

pub(super) fn silo_plans(data: &Value) -> Vec<SiloPlan> {
    let has_item = |name: &str| {
        json::array(data, "items")
            .chain(json::array(data, "fluids"))
            .any(|node| json::string(node, "name").as_deref() == Some(name))
    };
    let recipe =
        |name: &str| json::array(data, "recipes").find(|node| json::string(node, "name").as_deref() == Some(name));

    let mut plans = Vec::new();
    for node in json::array(data, "entities") {
        let (Some(name), Some(_)) = (json::string(node, "name"), json::string(node, "localised_name")) else {
            continue;
        };
        let is_base = name == BASE_SILO;
        // The hidden launch pad dummy of some mods has the silo type but cannot be built.
        let buildable = json::array(node, "items_to_place_this").next().is_some();
        if !is_base && !(json::string(node, "type").as_deref() == Some(BASE_SILO) && buildable) {
            continue;
        }

        let fixed = json::string(node, "fixed_recipe").and_then(|recipe_name| {
            let recipe = recipe(&recipe_name)?;
            let mut products = json::array(recipe, "products");
            let product = products.next()?;
            if products.next().is_some() || json::string(product, "type").as_deref() == Some("fluid") {
                return None;
            }
            let part = json::string(product, "name").filter(|part| has_item(part))?;
            Some((part, recipe_name))
        });
        let has_fixed = fixed.is_some();
        let (part, part_recipe) = match fixed {
            Some(found) => found,
            None => {
                let Some(recipe) = recipe(BASE_PART).filter(|_| has_item(BASE_PART)) else {
                    continue;
                };
                // Exports without silo data say nothing about what a modded silo builds, so
                // only a silo that can craft rocket parts is assumed to use them.
                if !is_base && !crafts(node, recipe) {
                    continue;
                }
                (BASE_PART.to_string(), BASE_PART.to_string())
            }
        };
        let parts = json::double(node, "rocket_parts_required")
            .filter(|&parts| parts > 0.0)
            .unwrap_or(DEFAULT_PARTS);
        plans.push(SiloPlan {
            name,
            part,
            part_recipe,
            has_fixed,
            parts,
        });
    }
    plans
}

/// Whether the machine lists the recipe or one of its crafting categories.
fn crafts(machine: &Value, recipe: &Value) -> bool {
    let Some(recipe_name) = json::string(recipe, "name") else {
        return false;
    };
    if json::strings(machine, "craftable_recipes").any(|name| name == recipe_name) {
        return true;
    }
    let categories = super::recipe_crafting_categories(recipe, &json::string(recipe, "category").unwrap_or_default());
    json::strings(machine, "crafting_categories").any(|category| categories.contains(&category))
}

/// A silo found in the loaded cache, ready for launch recipes.
struct Silo {
    base: bool,
    name: String,
    friendly_name: String,
    assembler: EntityId,
    part: ItemId,
    part_recipe: RecipeId,
    parts: f64,
}

impl Loader<'_> {
    /// Gives every silo but the base one its own rocket assembler.
    fn prepare_silos(&mut self, data: &Value) -> Vec<Silo> {
        let mut silos = Vec::new();
        for plan in silo_plans(data) {
            let cache = &self.cache;
            let (Some(&silo), Some(&part), Some(&part_recipe)) = (
                cache.assemblers().get(&plan.name),
                cache.items().get(&plan.part),
                cache.recipes().get(&plan.part_recipe),
            ) else {
                continue;
            };
            // In game a fixed recipe runs without being unlocked (SE's probe deploy recipe has no
            // technology), so it becomes usable exactly when the silo can be built.
            if plan.has_fixed
                && cache[part_recipe].unlock_technologies.is_empty()
                && !cache[silo].associated_items.is_empty()
            {
                self.link_entity_technologies(silo, part_recipe);
            }
            let cache = &self.cache;
            let friendly_name = cache[silo].friendly_name().to_string();
            let assembler = if plan.is_base() {
                self.cache.rocket_assembler()
            } else {
                let mut entity = Entity::new(
                    plan.assembler_name(),
                    format!("Rocket ({friendly_name})"),
                    EntityKind::Rocket,
                    EnergySource::Void,
                );
                entity
                    .base_mut()
                    .set_icon_and_color(Icon::Graphic(graphics::ROCKET_ASSEMBLER), Rgb::GRAY);
                self.cache.insert_entity(entity)
            };
            silos.push(Silo {
                base: plan.is_base(),
                friendly_name,
                name: plan.name,
                assembler,
                part,
                part_recipe,
                parts: plan.parts,
            });
        }
        silos
    }

    pub(super) fn load_rocket_launches(&mut self, data: &Value) -> Result<()> {
        let silos = self.prepare_silos(data);
        for key in ["items", "fluids"] {
            for node in json::array(data, key) {
                if json::get(node, "rocket_launch_products").is_none() {
                    continue;
                }
                let Some(name) = json::string(node, "name") else {
                    continue;
                };
                if silos.is_empty() {
                    log::error!("No Rocket silo / rocket part found! launch product for {name} will be ignored.");
                    continue;
                }
                for silo in &silos {
                    self.process_rocket_launch(node, &name, silo)?;
                }
            }
        }
        Ok(())
    }

    fn process_rocket_launch(&mut self, node: &Value, name: &str, silo: &Silo) -> Result<()> {
        let launched = self.item(name)?;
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
                return Err(invalid(format!("duplicate launch product of \"{name}\"")));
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

        let (recipe_name, friendly_name) = if silo.base {
            (
                format!("§§r:rl:launch-{item_name}"),
                format!("Rocket Launch: {item_friendly_name}"),
            )
        } else {
            (
                format!("§§r:rl:launch-{item_name}:{}", silo.name),
                format!("Rocket Launch: {item_friendly_name} ({})", silo.friendly_name),
            )
        };
        ensure_new(self.cache.recipes(), &recipe_name)?;
        let mut recipe = Recipe::new(
            recipe_name,
            friendly_name,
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
        self.add_ingredient(id, silo.part, silo.parts, f64::NAN, f64::NAN);

        let technologies: Vec<_> = self.cache[silo.part_recipe].unlock_technologies.iter().collect();
        for technology in technologies {
            self.unlock_recipe(technology, id);
        }
        self.cache.link_recipe_assembler(id, silo.assembler);
        self.register_recipe(id);
        Ok(())
    }
}
