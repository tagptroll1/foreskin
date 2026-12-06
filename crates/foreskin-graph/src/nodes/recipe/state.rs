//! The error and warning sets of a recipe node (`RecipeNode.GetUpdatedState`).

use foreskin_data::model::{DataCache, DataObject, FRange};

use super::RecipeNode;
use crate::nodes::{Flags, NodeState};

/// Error bits of recipe nodes.
pub mod recipe_errors {
    use super::Flags;

    pub const RECIPE_MISSING: Flags = Flags(1);
    pub const ASSEMBLER_MISSING: Flags = Flags(1 << 1);
    pub const BURNER_NO_FUEL_SET: Flags = Flags(1 << 2);
    pub const FUEL_MISSING: Flags = Flags(1 << 3);
    pub const INVALID_FUEL: Flags = Flags(1 << 4);
    pub const INVALID_FUEL_REMAINS: Flags = Flags(1 << 5);
    pub const A_MODULE_MISSING: Flags = Flags(1 << 6);
    pub const A_MODULE_LIMIT_EXCEEDED: Flags = Flags(1 << 7);
    pub const BEACON_MISSING: Flags = Flags(1 << 8);
    pub const B_MODULE_MISSING: Flags = Flags(1 << 9);
    pub const B_MODULE_LIMIT_EXCEEDED: Flags = Flags(1 << 10);
    pub const RECIPE_QUALITY_MISSING: Flags = Flags(1 << 11);
    pub const ASSEMBLER_QUALITY_MISSING: Flags = Flags(1 << 12);
    pub const BEACON_QUALITY_MISSING: Flags = Flags(1 << 13);
    pub const A_MODULE_QUALITY_MISSING: Flags = Flags(1 << 14);
    /// Never set: C# flags a beacon module's missing quality as `A_MODULE_QUALITY_MISSING`.
    pub const B_MODULE_QUALITY_MISSING: Flags = Flags(1 << 15);
    pub const INVALID_LINKS: Flags = Flags(1 << 18);
}

/// Warning bits of recipe nodes.
pub mod recipe_warnings {
    use super::Flags;

    pub const RECIPE_DISABLED: Flags = Flags(1);
    pub const RECIPE_UNAVAILABLE: Flags = Flags(1 << 1);
    pub const ASSEMBLER_DISABLED: Flags = Flags(1 << 2);
    pub const ASSEMBLER_UNAVAILABLE: Flags = Flags(1 << 3);
    pub const NO_AVAILABLE_ASSEMBLERS: Flags = Flags(1 << 4);
    pub const FUEL_UNAVAILABLE: Flags = Flags(1 << 5);
    pub const FUEL_UNCRAFTABLE: Flags = Flags(1 << 6);
    pub const NO_AVAILABLE_FUELS: Flags = Flags(1 << 7);
    pub const A_MODULE_DISABLED: Flags = Flags(1 << 8);
    pub const A_MODULE_UNAVAILABLE: Flags = Flags(1 << 9);
    pub const BEACON_DISABLED: Flags = Flags(1 << 10);
    pub const BEACON_UNAVAILABLE: Flags = Flags(1 << 11);
    pub const B_MODULE_DISABLED: Flags = Flags(1 << 12);
    pub const B_MODULE_UNAVAILABLE: Flags = Flags(1 << 13);
    pub const TEMPERATURE_FLUID_BURNER_INVALID_LINKS: Flags = Flags(1 << 14);
    pub const ASSEMBLER_QUALITY_DISABLED: Flags = Flags(1 << 15);
    pub const BEACON_QUALITY_DISABLED: Flags = Flags(1 << 16);
    pub const A_MODULES_QUALITY_DISABLED: Flags = Flags(1 << 17);
    pub const B_MODULES_QUALITY_DISABLED: Flags = Flags(1 << 18);
}

/// Whether a recipe can be made by any enabled assembler.
fn is_craftable(data: &DataCache, recipe: foreskin_data::model::RecipeId) -> bool {
    let recipe = &data[recipe];
    recipe.enabled() && recipe.assemblers.iter().any(|a| data[a].enabled())
}

impl RecipeNode {
    /// Recomputes the error and warning sets. Warnings are only looked at for a node without
    /// errors, so they never read an object that is missing from the preset.
    pub(crate) fn evaluate(
        &mut self,
        data: &DataCache,
        links_valid: bool,
        links_connected: bool,
        fuel_temperatures: FRange,
    ) -> NodeState {
        self.fuel_temperatures = fuel_temperatures;
        self.errors = self.collect_errors(data, links_valid);
        self.warnings = Flags::NONE;
        if !self.errors.is_empty() {
            return NodeState::Error;
        }
        self.warnings = self.collect_warnings(data);
        if !self.warnings.is_empty() {
            NodeState::Warning
        } else if links_connected {
            NodeState::Clean
        } else {
            NodeState::MissingLink
        }
    }

    fn collect_errors(&self, data: &DataCache, links_valid: bool) -> Flags {
        use recipe_errors::*;
        let mut errors = Flags::NONE;
        let recipe = &data[self.recipe.recipe];
        let assembler = &data[self.assembler.assembler];
        if recipe.is_missing {
            errors.insert(RECIPE_MISSING);
        }
        if data[self.recipe.quality].is_missing {
            errors.insert(RECIPE_QUALITY_MISSING);
        }
        if assembler.is_missing {
            errors.insert(ASSEMBLER_MISSING);
        }
        if data[self.assembler.quality].is_missing {
            errors.insert(ASSEMBLER_QUALITY_MISSING);
        }

        if assembler.is_burner() {
            match self.fuel {
                None => errors.insert(BURNER_NO_FUEL_SET),
                Some(fuel) => {
                    if data[fuel].is_missing {
                        errors.insert(FUEL_MISSING);
                    }
                    if !assembler.fuels.contains(fuel) {
                        errors.insert(INVALID_FUEL);
                    }
                    if data[fuel].burn_result != self.fuel_remains(data) {
                        errors.insert(INVALID_FUEL_REMAINS);
                    }
                }
            }
        }

        if self.assembler_modules.iter().any(|m| data[m.module].is_missing) {
            errors.insert(A_MODULE_MISSING);
        }
        if self.assembler_modules.len() as i64 > i64::from(assembler.module_slots) {
            errors.insert(A_MODULE_LIMIT_EXCEEDED);
        }
        if self.assembler_modules.iter().any(|m| data[m.quality].is_missing) {
            errors.insert(A_MODULE_QUALITY_MISSING);
        }

        match self.beacon.filter(|b| data[b.beacon].beacon().is_some()) {
            Some(selected) => {
                let beacon = &data[selected.beacon];
                if beacon.is_missing {
                    errors.insert(BEACON_MISSING);
                }
                if data[selected.quality].is_missing {
                    errors.insert(BEACON_QUALITY_MISSING);
                }
                if self.beacon_modules.iter().any(|m| data[m.module].is_missing) {
                    errors.insert(B_MODULE_MISSING);
                }
                if self.beacon_modules.len() as i64 > i64::from(beacon.module_slots) {
                    errors.insert(B_MODULE_LIMIT_EXCEEDED);
                }
                // C# sets the assembler module flag here.
                if self.beacon_modules.iter().any(|m| data[m.quality].is_missing) {
                    errors.insert(A_MODULE_QUALITY_MISSING);
                }
            }
            None if !self.beacon_modules.is_empty() => errors.insert(B_MODULE_LIMIT_EXCEEDED),
            None => {}
        }

        if !links_valid {
            errors.insert(INVALID_LINKS);
        }
        errors
    }

    fn collect_warnings(&self, data: &DataCache) -> Flags {
        use recipe_warnings::*;
        let mut warnings = Flags::NONE;
        let recipe = &data[self.recipe.recipe];
        let assembler = &data[self.assembler.assembler];

        if !recipe.enabled() {
            warnings.insert(RECIPE_DISABLED);
        }
        if !recipe.available {
            warnings.insert(RECIPE_UNAVAILABLE);
        }

        if !assembler.enabled() {
            warnings.insert(ASSEMBLER_DISABLED);
        }
        if !data.is_entity_available(self.assembler.assembler) {
            warnings.insert(ASSEMBLER_UNAVAILABLE);
        }
        if !data[self.assembler.quality].enabled() {
            warnings.insert(ASSEMBLER_QUALITY_DISABLED);
        }
        if !recipe.assemblers.iter().any(|a| data[a].enabled()) {
            warnings.insert(NO_AVAILABLE_ASSEMBLERS);
        }

        if let Some(fuel) = self.fuel {
            let fuel_item = &data[fuel];
            if !fuel_item.available {
                warnings.insert(FUEL_UNAVAILABLE);
            }
            if !fuel_item.production_recipes.iter().any(|r| is_craftable(data, r)) {
                warnings.insert(FUEL_UNCRAFTABLE);
            }
            let any_fuel = assembler
                .fuels
                .iter()
                .any(|f| data[f].enabled() && data[f].production_recipes.iter().any(|r| is_craftable(data, r)));
            if !any_fuel {
                warnings.insert(NO_AVAILABLE_FUELS);
            }
        }

        if self.assembler_modules.iter().any(|m| !data[m.module].enabled()) {
            warnings.insert(A_MODULE_DISABLED);
        }
        if self
            .assembler_modules
            .iter()
            .any(|m| !data.is_module_available(m.module))
        {
            warnings.insert(A_MODULE_UNAVAILABLE);
        }
        if self.assembler_modules.iter().any(|m| !data[m.quality].enabled()) {
            warnings.insert(A_MODULES_QUALITY_DISABLED);
        }

        if let Some(selected) = self.beacon.filter(|b| data[b.beacon].beacon().is_some()) {
            if !data[selected.beacon].enabled() {
                warnings.insert(BEACON_DISABLED);
            }
            if !data.is_entity_available(selected.beacon) {
                warnings.insert(BEACON_UNAVAILABLE);
            }
            if !data[selected.quality].enabled() {
                warnings.insert(BEACON_QUALITY_DISABLED);
            }
        }
        if self.beacon_modules.iter().any(|m| !data[m.module].enabled()) {
            warnings.insert(B_MODULE_DISABLED);
        }
        if self.beacon_modules.iter().any(|m| !data.is_module_available(m.module)) {
            warnings.insert(B_MODULE_UNAVAILABLE);
        }
        if self.beacon_modules.iter().any(|m| !data[m.quality].enabled()) {
            warnings.insert(B_MODULES_QUALITY_DISABLED);
        }

        if assembler.is_temperature_fluid_burner && !self.fuel_temperatures.is_point() {
            warnings.insert(TEMPERATURE_FLUID_BURNER_INVALID_LINKS);
        }
        warnings
    }
}
