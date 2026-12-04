//! Crafting categories and recipe <-> machine links (`PresetCraftingCompatibility.cs`).

use std::collections::HashMap;

use serde_json::Value;

use super::{Loader, json};
use crate::model::RecipeId;

fn push_unique(list: &mut Vec<String>, value: String) {
    if !list.contains(&value) {
        list.push(value);
    }
}

/// The primary category plus `crafting_categories` and `additional_categories`, each once.
pub fn recipe_crafting_categories(recipe: &Value, primary_category: &str) -> Vec<String> {
    let mut categories = vec![primary_category.to_string()];
    let extra = json::strings(recipe, "crafting_categories").chain(json::strings(recipe, "additional_categories"));
    for category in extra {
        push_unique(&mut categories, category);
    }
    categories
}

/// Category -> entity names, from the exported `crafting_category_machines` table and the
/// entities' own `crafting_categories`.
pub fn build_crafting_category_machines(data: &Value) -> HashMap<String, Vec<String>> {
    let mut map: HashMap<String, Vec<String>> = HashMap::new();
    if let Some(exported) = json::get(data, "crafting_category_machines").and_then(Value::as_object) {
        for (category, entities) in exported {
            let names = map.entry(category.clone()).or_default();
            for name in json::elements(entities).filter_map(json::string_value) {
                push_unique(names, name);
            }
        }
    }
    for entity in json::array(data, "entities") {
        let Some(name) = json::string(entity, "name") else {
            continue;
        };
        for category in json::strings(entity, "crafting_categories") {
            push_unique(map.entry(category).or_default(), name.clone());
        }
    }
    map
}

/// Whether the export lists a machine for any of the categories.
pub fn recipe_has_crafting_machine(categories: &[String], machines: &HashMap<String, Vec<String>>) -> bool {
    categories
        .iter()
        .any(|category| machines.get(category).is_some_and(|names| !names.is_empty()))
}

impl Loader<'_> {
    /// After entity load: drops the player from machine-only recipes and flags craftability for
    /// post-load pruning.
    pub(super) fn finalize_recipe_crafting_links(&mut self) {
        let player = self.cache.player_assembler();
        let recipes: Vec<RecipeId> = self.cache.recipes().values().copied().collect();
        for id in recipes {
            if self.cache[id].hide_from_player_crafting
                && self.cache[id].assemblers.remove(player)
                && let Some(data) = self.cache[player].assembler_mut()
            {
                data.recipes.remove(id);
            }
            let craftable = recipe_has_crafting_machine(
                &self.cache[id].crafting_category_keys,
                &self.session.crafting_category_machines,
            );
            self.cache[id].has_crafting_machine_in_preset = craftable;
        }
    }
}
