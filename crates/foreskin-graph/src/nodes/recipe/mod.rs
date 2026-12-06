//! Recipe nodes (`RecipeNode.cs`, `RecipeNode.Display.cs`): an assembler making a recipe, with
//! modules, beacons, fuel and quality.
//!
//! The node holds what the user chose; the math lives in the sibling files: `effects` (speed,
//! productivity, consumption, pollution and quality multipliers), `rates` (inputs and outputs
//! with their per-craft amounts, factory rate), `state` (error and warning sets) and
//! `display` (messages and the per-building and total figures shown on the node).
//!
//! Anything that changes inputs or outputs has to go through
//! [`Graph::edit_recipe`](crate::graph::Graph::edit_recipe), which refreshes them, drops the
//! links that no longer fit and updates the node's state.

mod display;
mod effects;
mod rates;
mod setup;
mod state;

#[cfg(test)]
mod state_tests;
#[cfg(test)]
mod tests;

use foreskin_data::model::{DataCache, EntityId, FRange, ItemId};

use super::Flags;
use crate::quality::{AssemblerQualityPair, BeaconQualityPair, ItemQualityPair, ModuleQualityPair, RecipeQualityPair};

pub use state::{recipe_errors, recipe_warnings};

#[derive(Debug, Clone)]
pub struct RecipeNode {
    recipe: RecipeQualityPair,
    assembler: AssemblerQualityPair,
    fuel: Option<ItemId>,
    /// Set when a save names a burnt item other than the fuel's burn result.
    fuel_remains_override: Option<ItemId>,
    beacon: Option<BeaconQualityPair>,
    beacon_count: f64,
    beacons_per_assembler: f64,
    beacons_const: f64,
    assembler_modules: Vec<ModuleQualityPair>,
    beacon_modules: Vec<ModuleQualityPair>,
    neighbour_count: f64,
    extra_productivity_bonus: f64,
    /// With a quality bonus, products take this many extra quality steps.
    max_quality_steps: u32,
    low_priority: bool,

    pub(super) inputs: Vec<ItemQualityPair>,
    input_rates: Vec<f64>,
    pub(super) outputs: Vec<ItemQualityPair>,
    output_rates: Vec<f64>,
    is_fuel_part_of_recipe_inputs: bool,
    is_fuel_remains_part_of_recipe_outputs: bool,
    /// The temperatures reaching a temperature dependent fuel burner, as of the last update.
    fuel_temperatures: FRange,

    errors: Flags,
    warnings: Flags,
}

impl RecipeNode {
    /// A node without fuel, modules or beacon. Inputs and outputs are those of the recipe.
    pub(crate) fn new(
        data: &DataCache,
        recipe: RecipeQualityPair,
        assembler: AssemblerQualityPair,
        max_quality_steps: u32,
        rate_multiplier: f64,
    ) -> Self {
        let mut node = Self {
            recipe,
            assembler,
            fuel: None,
            fuel_remains_override: None,
            beacon: None,
            beacon_count: 0.0,
            beacons_per_assembler: 0.0,
            beacons_const: 0.0,
            assembler_modules: Vec::new(),
            beacon_modules: Vec::new(),
            neighbour_count: 0.0,
            extra_productivity_bonus: 0.0,
            max_quality_steps,
            low_priority: false,
            inputs: Vec::new(),
            input_rates: Vec::new(),
            outputs: Vec::new(),
            output_rates: Vec::new(),
            is_fuel_part_of_recipe_inputs: false,
            is_fuel_remains_part_of_recipe_outputs: false,
            fuel_temperatures: FRange::ignored(),
            errors: Flags::NONE,
            warnings: Flags::NONE,
        };
        node.update_inputs_and_outputs(data, rate_multiplier);
        node
    }

    pub fn recipe(&self) -> RecipeQualityPair {
        self.recipe
    }

    /// The selected assembler.
    pub fn assembler(&self) -> EntityId {
        self.assembler.assembler
    }

    pub fn selected_assembler(&self) -> AssemblerQualityPair {
        self.assembler
    }

    pub fn set_assembler(&mut self, assembler: AssemblerQualityPair) {
        self.assembler = assembler;
    }

    pub fn fuel(&self) -> Option<ItemId> {
        self.fuel
    }

    /// Changing the fuel forgets a burnt item set by hand.
    pub fn set_fuel(&mut self, fuel: Option<ItemId>) {
        if self.fuel != fuel {
            self.fuel = fuel;
            self.fuel_remains_override = None;
        }
    }

    /// What the fuel leaves behind: the burnt item set by hand, else the fuel's burn result.
    pub fn fuel_remains(&self, data: &DataCache) -> Option<ItemId> {
        self.fuel_remains_override
            .or_else(|| self.fuel.and_then(|fuel| data[fuel].burn_result))
    }

    /// Sets the burnt item (from a save); ignored if it is the fuel's own burn result.
    pub fn set_burnt_override(&mut self, data: &DataCache, item: Option<ItemId>) {
        if self.fuel.is_none_or(|fuel| data[fuel].burn_result != item) {
            self.fuel_remains_override = item;
        }
    }

    pub fn beacon(&self) -> Option<BeaconQualityPair> {
        self.beacon
    }

    pub fn set_beacon(&mut self, beacon: Option<BeaconQualityPair>) {
        self.beacon = beacon;
    }

    pub fn beacon_count(&self) -> f64 {
        self.beacon_count
    }

    pub fn set_beacon_count(&mut self, count: f64) {
        self.beacon_count = count;
    }

    pub fn beacons_per_assembler(&self) -> f64 {
        self.beacons_per_assembler
    }

    pub fn set_beacons_per_assembler(&mut self, beacons: f64) {
        self.beacons_per_assembler = beacons;
    }

    /// Beacons added regardless of the number of assemblers.
    pub fn beacons_const(&self) -> f64 {
        self.beacons_const
    }

    pub fn set_beacons_const(&mut self, beacons: f64) {
        self.beacons_const = beacons;
    }

    pub fn assembler_modules(&self) -> &[ModuleQualityPair] {
        &self.assembler_modules
    }

    pub fn assembler_modules_mut(&mut self) -> &mut Vec<ModuleQualityPair> {
        &mut self.assembler_modules
    }

    pub fn beacon_modules(&self) -> &[ModuleQualityPair] {
        &self.beacon_modules
    }

    pub fn beacon_modules_mut(&mut self) -> &mut Vec<ModuleQualityPair> {
        &mut self.beacon_modules
    }

    /// Reactors: the number of neighbouring reactors.
    pub fn neighbour_count(&self) -> f64 {
        self.neighbour_count
    }

    pub fn set_neighbour_count(&mut self, count: f64) {
        self.neighbour_count = count;
    }

    pub fn extra_productivity_bonus(&self) -> f64 {
        self.extra_productivity_bonus
    }

    pub fn set_extra_productivity_bonus(&mut self, bonus: f64) {
        self.extra_productivity_bonus = bonus;
    }

    pub fn max_quality_steps(&self) -> u32 {
        self.max_quality_steps
    }

    pub fn set_max_quality_steps(&mut self, steps: u32) {
        self.max_quality_steps = steps;
    }

    /// The solver prefers other nodes over a low priority one.
    pub fn low_priority(&self) -> bool {
        self.low_priority
    }

    pub fn set_low_priority(&mut self, low_priority: bool) {
        self.low_priority = low_priority;
    }

    pub fn is_fuel_part_of_recipe_inputs(&self) -> bool {
        self.is_fuel_part_of_recipe_inputs
    }

    pub fn is_fuel_remains_part_of_recipe_outputs(&self) -> bool {
        self.is_fuel_remains_part_of_recipe_outputs
    }

    pub fn error_set(&self) -> Flags {
        self.errors
    }

    pub fn warning_set(&self) -> Flags {
        self.warnings
    }

    pub fn inputs(&self) -> &[ItemQualityPair] {
        &self.inputs
    }

    pub fn outputs(&self) -> &[ItemQualityPair] {
        &self.outputs
    }

    /// The temperatures reaching a temperature dependent fuel burner, as of the last update of
    /// the node's state; ignored for other nodes.
    pub fn fuel_temperatures(&self) -> FRange {
        self.fuel_temperatures
    }

    pub(crate) fn set_fuel_temperatures(&mut self, range: FRange) {
        self.fuel_temperatures = range;
    }
}
