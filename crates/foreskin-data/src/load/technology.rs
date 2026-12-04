//! Technologies and their unlocks (`PresetDataLoader.cs`).

use serde_json::Value;

use super::{Loader, Result, ensure_new, invalid, json};
use crate::model::{DataObject, RecipeId, Technology, TechnologyId};

impl Loader<'_> {
    pub(super) fn unlock_recipe(&mut self, technology: TechnologyId, recipe: RecipeId) {
        self.cache[recipe].unlock_technologies.insert(technology);
        self.cache[technology].unlocked_recipes.insert(recipe);
    }

    pub(super) fn process_technology(&mut self, node: &Value) -> Result<()> {
        let (Some(name), Some(localised_name)) = (json::string(node, "name"), json::string(node, "localised_name"))
        else {
            return Ok(());
        };
        ensure_new(self.cache.technologies(), &name)?;
        let mut technology = Technology::new(name, localised_name);
        if let Some((icon, color)) = json::string(node, "icon_name").and_then(|n| self.cached_icon(&n)) {
            technology.base.set_icon_and_color(icon, color);
        }
        // "enabled" false appears to mean hidden from the tech screen.
        technology.available =
            json::boolean(node, "hidden") != Some(true) && json::boolean(node, "enabled") == Some(true);
        let id = self.cache.add_technology(technology);

        for recipe in json::strings(node, "recipes") {
            if let Some(&recipe) = self.cache.recipes().get(&recipe) {
                self.unlock_recipe(id, recipe);
            }
        }
        for quality in json::strings(node, "qualities") {
            if let Some(&quality) = self.cache.qualities().get(&quality) {
                self.cache[quality].unlock_technologies.insert(id);
                self.cache[id].unlocked_qualities.insert(quality);
            }
        }
        if json::get(node, "unlocks-mining-with-fluid").is_some() {
            for recipe in self.session.mining_with_fluid_recipes.clone() {
                self.unlock_recipe(id, recipe);
            }
        }
        for ingredient in json::array(node, "research_unit_ingredients") {
            let amount = json::double(ingredient, "amount").unwrap_or(0.0);
            if let Some(pack) = json::string(ingredient, "name").filter(|_| amount != 0.0) {
                let pack = self.item(&pack)?;
                self.cache[id].add_science_pack(pack, amount);
                self.cache[pack].consumption_technologies.insert(id);
            }
        }

        let name = self.cache[id].name().to_string();
        self.cache.technologies_mut().insert(name, id);
        Ok(())
    }

    /// Second pass, once every technology exists.
    pub(super) fn process_technology_prerequisites(&mut self, node: &Value) -> Result<()> {
        let Some(name) = json::string(node, "name") else {
            return Ok(());
        };
        let Some(&id) = self.cache.technologies().get(&name) else {
            return Err(invalid(format!("unknown technology \"{name}\"")));
        };
        for prerequisite in json::strings(node, "prerequisites") {
            if let Some(&prerequisite) = self.cache.technologies().get(&prerequisite) {
                self.add_prerequisite(id, prerequisite);
            }
        }
        // The whole tree stems from the starting technology.
        if self.cache[id].prerequisites.is_empty() {
            self.add_prerequisite(id, self.cache.starting_tech());
        }
        Ok(())
    }

    fn add_prerequisite(&mut self, technology: TechnologyId, prerequisite: TechnologyId) {
        self.cache[technology].prerequisites.insert(prerequisite);
        self.cache[prerequisite].post_techs.insert(technology);
    }
}
