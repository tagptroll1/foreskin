//! Lookups that only live while a preset document is parsed (`PresetLoadSession.cs`).

use std::collections::HashMap;

use crate::model::{ItemId, ModuleId, QualityId, RecipeId};

/// Resource category of offshore pump recipes.
pub(super) const WATER_TILE_CATEGORY: &str = "<<foreman_resource_category_water_tile>>";
/// Fuel category of every fluid with a fuel value.
pub(super) const LIQUID_FUELS: &str = "§§fc:liquids";

#[derive(Debug, Default)]
pub(super) struct LoadSession {
    pub crafting_categories: HashMap<String, Vec<RecipeId>>,
    pub module_categories: HashMap<String, Vec<ModuleId>>,
    pub resource_categories: HashMap<String, Vec<RecipeId>>,
    pub fuel_categories: HashMap<String, Vec<ItemId>>,
    // Names resolved once all items or qualities exist.
    pub burn_results: HashMap<ItemId, String>,
    pub spoil_results: HashMap<ItemId, String>,
    pub next_qualities: HashMap<QualityId, String>,
    pub mining_with_fluid_recipes: Vec<RecipeId>,
    /// Recipe category -> entities that can craft it.
    pub crafting_category_machines: HashMap<String, Vec<String>>,
}

impl LoadSession {
    pub fn new() -> Self {
        let mut session = Self::default();
        session
            .resource_categories
            .insert(WATER_TILE_CATEGORY.to_string(), Vec::new());
        session.fuel_categories.insert(LIQUID_FUELS.to_string(), Vec::new());
        session
    }
}
