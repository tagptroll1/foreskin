//! Placeholders for objects a save references but the preset lacks
//! (`DataCacheImportHandlers.cs`).

use std::collections::HashMap;
use std::fmt;

use super::DataCache;
use crate::model::{
    EnergySource, Entity, EntityKind, Item, ItemId, Module, PlantProcess, PlantProcessId, PlantShort, Quality,
    QualityId, Recipe, RecipeId, RecipeShort,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportError {
    /// A recipe or plant process names an item that was not imported first.
    UnknownItem(String),
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownItem(name) => write!(f, "unknown item \"{name}\""),
        }
    }
}

impl std::error::Error for ImportError {}

impl DataCache {
    /// A loaded item, else a missing one.
    fn known_or_missing_item(&self, name: &str) -> Result<ItemId, ImportError> {
        self.items()
            .get(name)
            .or_else(|| self.missing_items().get(name))
            .copied()
            .ok_or_else(|| ImportError::UnknownItem(name.to_string()))
    }

    fn resolve_amounts(&self, amounts: &[(String, f64)]) -> Result<Vec<(ItemId, f64)>, ImportError> {
        amounts
            .iter()
            .map(|(name, amount)| Ok((self.known_or_missing_item(name)?, *amount)))
            .collect()
    }

    /// Adds a missing (non-fluid) item for every name that is neither loaded nor missing yet.
    pub fn process_imported_items<'a>(&mut self, names: impl IntoIterator<Item = &'a str>) {
        for name in names {
            if self.known_or_missing_item(name).is_ok() {
                continue;
            }
            let mut item = Item::new(name, name, self.missing_subgroup(), "");
            item.is_missing = true;
            let id = self.add_item(item);
            self.missing_items_mut().insert(name, id);
        }
    }

    /// Maps each saved `(name, level)` quality to one of this cache, creating a missing one
    /// when no quality has that level.
    pub fn process_imported_qualities<'a>(
        &mut self,
        pairs: impl IntoIterator<Item = (&'a str, i32)>,
    ) -> HashMap<String, QualityId> {
        let mut map = HashMap::new();
        for (name, level) in pairs {
            let id = self
                .find_quality(name, level)
                .unwrap_or_else(|| self.add_missing_quality(name, level));
            map.insert(name.to_string(), id);
        }
        map
    }

    fn find_quality(&self, name: &str, level: i32) -> Option<QualityId> {
        let has_level = |id: &QualityId| self[*id].level == level;
        let named = |id: Option<&QualityId>| id.copied().filter(has_level);
        named(self.qualities().get(name))
            .or_else(|| named(self.missing_qualities().get(name)))
            // same level in the base chain
            .or_else(|| self.quality_chain(self.default_quality()).find(has_level))
            // any quality of that level
            .or_else(|| self.qualities().values().copied().find(has_level))
            .or_else(|| self.missing_qualities().values().copied().find(has_level))
    }

    fn add_missing_quality(&mut self, name: &str, level: i32) -> QualityId {
        let mut unique = name.to_string();
        while self.qualities().contains_key(&unique) || self.missing_qualities().contains_key(&unique) {
            unique.push('_');
        }
        let mut quality = Quality::new(unique.clone(), name, "-");
        quality.is_missing = true;
        quality.level = level;
        let id = self.add_quality(quality);
        self.missing_qualities_mut().insert(unique, id);
        id
    }

    pub fn process_imported_assemblers<'a>(&mut self, names: impl IntoIterator<Item = &'a str>) {
        for name in names {
            if self.assemblers().contains_key(name) || self.missing_assemblers().contains_key(name) {
                continue;
            }
            // The real kind is unknown; fuel and recipe sort it out.
            let mut entity = Entity::new(name, name, EntityKind::Assembler, EnergySource::Void);
            entity.is_missing = true;
            let id = self.add_entity(entity);
            self.missing_assemblers_mut().insert(name, id);
        }
    }

    pub fn process_imported_modules<'a>(&mut self, names: impl IntoIterator<Item = &'a str>) {
        for name in names {
            if self.modules().contains_key(name) || self.missing_modules().contains_key(name) {
                continue;
            }
            let mut module = Module::new(name, name);
            module.is_missing = true;
            let id = self.add_module(module);
            self.missing_modules_mut().insert(name, id);
        }
    }

    pub fn process_imported_beacons<'a>(&mut self, names: impl IntoIterator<Item = &'a str>) {
        for name in names {
            if self.beacons().contains_key(name) || self.missing_beacons().contains_key(name) {
                continue;
            }
            let mut beacon = Entity::new_beacon(name, name, EnergySource::Void);
            beacon.is_missing = true;
            let id = self.add_entity(beacon);
            self.missing_beacons_mut().insert(name, id);
        }
    }

    /// Resolves each saved recipe to a loaded one with the same name and item names (amounts
    /// may differ), else to a missing one. Returns saved recipe id -> recipe.
    pub fn process_imported_recipes(&mut self, shorts: &[RecipeShort]) -> Result<HashMap<i64, RecipeId>, ImportError> {
        let mut links = HashMap::new();
        for short in shorts {
            let id = match self.find_loaded_recipe(short).or_else(|| self.missing_recipe(short)) {
                Some(id) => id,
                None => self.add_missing_recipe(short)?,
            };
            links.entry(short.recipe_id).or_insert(id);
        }
        Ok(links)
    }

    fn find_loaded_recipe(&self, short: &RecipeShort) -> Option<RecipeId> {
        let id = *self.recipes().get(&short.name)?;
        let recipe = &self[id];
        let item = |name: &str| self.items().get(name).copied();
        let matches = short.ingredients.len() == recipe.ingredients.len()
            && short.products.len() == recipe.products.len()
            && short
                .ingredients
                .iter()
                .all(|(n, _)| item(n).is_some_and(|i| recipe.ingredient(i).is_some()))
            && short
                .products
                .iter()
                .all(|(n, _)| item(n).is_some_and(|i| recipe.product(i).is_some()));
        matches.then_some(id)
    }

    fn add_missing_recipe(&mut self, short: &RecipeShort) -> Result<RecipeId, ImportError> {
        let ingredients = self.resolve_amounts(&short.ingredients)?;
        let products = self.resolve_amounts(&short.products)?;

        let name = short.name.as_str();
        let mut recipe = Recipe::new(name, name, self.missing_subgroup(), "");
        recipe.is_missing = true;
        let id = self.add_recipe(recipe);
        for (item, amount) in ingredients {
            self.recipe_add_ingredient(id, item, amount, f64::NAN, f64::NAN);
        }
        for (item, amount) in products {
            self.recipe_add_product(id, item, amount, 0.0, f64::NAN);
        }
        self.link_recipe_assembler(id, self.helpers.missing_assembler);
        self.store.missing_recipes.push((short.clone(), id));
        Ok(id)
    }

    /// Like [`Self::process_imported_recipes`] for plant processes. Returns saved plant id ->
    /// process.
    pub fn process_imported_plant_processes(
        &mut self,
        shorts: &[PlantShort],
    ) -> Result<HashMap<i64, PlantProcessId>, ImportError> {
        let mut links = HashMap::new();
        for short in shorts {
            let id = match self
                .find_loaded_plant_process(short)
                .or_else(|| self.missing_plant_process(short))
            {
                Some(id) => id,
                None => self.add_missing_plant_process(short)?,
            };
            links.entry(short.plant_id).or_insert(id);
        }
        Ok(links)
    }

    fn find_loaded_plant_process(&self, short: &PlantShort) -> Option<PlantProcessId> {
        let id = *self.plant_processes().get(&short.name)?;
        let plant = &self[id];
        let matches = short.products.len() == plant.products.len()
            && short
                .products
                .iter()
                .all(|(n, _)| self.items().get(n).is_some_and(|&i| plant.product_amount(i).is_some()));
        matches.then_some(id)
    }

    fn add_missing_plant_process(&mut self, short: &PlantShort) -> Result<PlantProcessId, ImportError> {
        let products = self.resolve_amounts(&short.products)?;
        let mut plant = PlantProcess::new(short.name.as_str());
        plant.is_missing = true;
        for (item, amount) in products {
            plant.add_product(item, amount);
        }
        let id = self.add_plant_process(plant);
        self.store.missing_plant_processes.push((short.clone(), id));
        Ok(id)
    }
}
