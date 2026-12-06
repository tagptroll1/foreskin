//! What a recipe node shows: error and warning messages, and the figures of one assembler and
//! of all of them (`RecipeNode.Display.cs`, `GetErrors`/`GetWarnings`).
//!
//! The totals take the solved number of assemblers (`actual_set_value`) as an argument, since
//! the solved rate belongs to the graph's node.

use foreskin_data::model::{DataCache, DataObject, EnergySource, EntityKind};

use super::RecipeNode;
use super::state::{recipe_errors as e, recipe_warnings as w};

impl RecipeNode {
    pub(crate) fn error_messages(&self, data: &DataCache) -> Vec<String> {
        let mut out = Vec::new();
        let set = self.errors;
        let assembler = &data[self.assembler.assembler];

        if set.contains(e::RECIPE_MISSING) {
            let name = data[self.recipe.recipe].friendly_name();
            // Nothing else matters for a recipe that is gone: the node can only be deleted.
            return vec![format!("> Recipe \"{name}\" doesnt exist in preset!")];
        }
        if set.contains(e::RECIPE_QUALITY_MISSING) {
            let name = data[self.recipe.quality].friendly_name();
            out.push(format!("> Recipe's Quality \"{name}\" doesnt exist in preset!"));
        }
        if set.contains(e::ASSEMBLER_MISSING) {
            let name = assembler.friendly_name();
            out.push(format!("> Assembler \"{name}\" doesnt exist in preset!"));
        }
        if set.contains(e::ASSEMBLER_QUALITY_MISSING) {
            let name = data[self.assembler.quality].friendly_name();
            out.push(format!("> Assembler's Quality \"{name}\" doesnt exist in preset!"));
        }

        if set.contains(e::BURNER_NO_FUEL_SET) {
            out.push("> Burner Assembler has no fuel set!".to_string());
        }
        if set.contains(e::FUEL_MISSING) {
            out.push("> Burner Assembler's fuel doesnt exist in preset!".to_string());
        }
        if set.contains(e::INVALID_FUEL) {
            out.push("> Burner Assembler has an invalid fuel set!".to_string());
        }
        if set.contains(e::INVALID_FUEL_REMAINS) {
            out.push("> Burning result doesnt match fuel's burn result!".to_string());
        }
        if set.contains(e::A_MODULE_MISSING) {
            out.push("> Some of the assembler modules dont exist in preset!".to_string());
        }
        if set.contains(e::A_MODULE_LIMIT_EXCEEDED) {
            out.push(format!(
                "> Assembler has too many modules ({}/{})!",
                self.assembler_modules.len(),
                assembler.module_slots
            ));
        }
        if set.contains(e::A_MODULE_QUALITY_MISSING) {
            // C# looks at the assembler modules only and fails when the beacon modules were
            // the ones with the missing quality; those are named here.
            let module = self
                .assembler_modules
                .iter()
                .chain(&self.beacon_modules)
                .find(|m| data[m.quality].is_missing);
            let name = module.map_or("", |m| data[m.quality].friendly_name());
            out.push(format!(
                "> Assembler's Module's Quality \"{name}\" doesnt exist in preset!"
            ));
        }

        if set.contains(e::BEACON_MISSING) {
            let name = self.beacon.map_or("(none)", |b| data[b.beacon].friendly_name());
            out.push(format!("> Beacon \"{name}\" doesnt exist in preset!"));
        }
        if set.contains(e::BEACON_QUALITY_MISSING) {
            let name = self.beacon.map_or("(none)", |b| data[b.quality].friendly_name());
            out.push(format!("> Beacon's Quality \"{name}\" doesnt exist in preset!"));
        }
        if set.contains(e::B_MODULE_MISSING) {
            out.push("> Some of the beacon modules dont exist in preset!".to_string());
        }
        if set.contains(e::B_MODULE_LIMIT_EXCEEDED) {
            out.push("> Beacon has too many modules!".to_string());
        }
        if set.contains(e::B_MODULE_QUALITY_MISSING) {
            let module = self.beacon_modules.iter().find(|m| data[m.quality].is_missing);
            let name = module.map_or("", |m| data[m.quality].friendly_name());
            out.push(format!(
                "> Beacon's Module's Quality \"{name}\" doesnt exist in preset!"
            ));
        }

        if set.contains(e::INVALID_LINKS) {
            out.push("> Some links are invalid!".to_string());
        }
        out
    }

    /// Lines starting with `X>` are the ones that make the node unusable, `>` the others.
    pub(crate) fn warning_messages(&self) -> Vec<String> {
        let mut out = Vec::new();
        let set = self.warnings;
        let mut say = |flag, text: &str| {
            if set.contains(flag) {
                out.push(text.to_string());
            }
        };

        say(w::RECIPE_DISABLED, "X> Selected recipe is disabled.");
        say(
            w::RECIPE_UNAVAILABLE,
            "X> Selected recipe is unavailable in regular play.",
        );

        if set.contains(w::NO_AVAILABLE_ASSEMBLERS) {
            say(w::NO_AVAILABLE_ASSEMBLERS, "X> No enabled assemblers for this recipe.");
        } else {
            say(w::ASSEMBLER_DISABLED, "> Selected assembler is disabled.");
            say(
                w::ASSEMBLER_UNAVAILABLE,
                "> Selected assembler is unavailable in regular play.",
            );
        }

        if set.contains(w::NO_AVAILABLE_FUELS) {
            say(w::NO_AVAILABLE_FUELS, "X> No fuel can be produced.");
        } else {
            say(w::FUEL_UNAVAILABLE, "> Selected fuel is unavailable in regular play.");
            say(w::FUEL_UNCRAFTABLE, "> Selected fuel cant be produced.");
        }
        say(
            w::TEMPERATURE_FLUID_BURNER_INVALID_LINKS,
            "> Temperature based fuel uses multiple incoming temperatures (fuel use # might be wrong).",
        );

        say(w::A_MODULE_DISABLED, "> Some selected assembler modules are disabled.");
        say(
            w::A_MODULE_UNAVAILABLE,
            "> Some selected assembler modules are unavailable in regular play.",
        );
        say(w::BEACON_DISABLED, "> Selected beacon is disabled.");
        say(
            w::BEACON_UNAVAILABLE,
            "> Selected beacon is unavailable in regular play.",
        );
        say(w::B_MODULE_DISABLED, "> Some selected beacon modules are disabled.");
        say(
            w::B_MODULE_UNAVAILABLE,
            "> Some selected beacon modules are unavailable in regular play.",
        );
        out
    }

    // ----------------------------------------------------------------- generators

    /// Lowest temperature a generator uses: above the fluid's default temperature (where it
    /// makes nothing) and not below what the recipe accepts. `None` for other assemblers.
    pub fn generator_minimum_temperature(&self, data: &DataCache) -> Option<f64> {
        if data[self.assembler.assembler].kind != EntityKind::Generator {
            return None;
        }
        // A generator has one input, the fluid it burns.
        let fluid = data[self.recipe.recipe].ingredients.first()?;
        let default = data[fluid.item].fluid.as_ref()?.default_temperature;
        Some((default + 0.1).max(fluid.temperature.min))
    }

    /// Highest temperature a generator accepts; `None` for other assemblers.
    pub fn generator_maximum_temperature(&self, data: &DataCache) -> Option<f64> {
        if data[self.assembler.assembler].kind != EntityKind::Generator {
            return None;
        }
        Some(data[self.recipe.recipe].ingredients.first()?.temperature.max)
    }

    /// Share of the full power a generator makes at an incoming temperature: how far above
    /// the fluid's default temperature it is compared to the assembler's operating
    /// temperature, at most 1. `None` without a fluid input.
    pub fn generator_effectivity(&self, data: &DataCache, average_temperature: f64) -> Option<f64> {
        let fluid = data[self.recipe.recipe].ingredients.first()?;
        let default = data[fluid.item].fluid.as_ref()?.default_temperature;
        let operation = data[self.assembler.assembler].operation_temperature;
        Some(((average_temperature - default) / (operation - default)).min(1.0))
    }

    /// Watts one generator makes; only a steam-like generator is scaled by the temperature
    /// that reaches it.
    pub fn generator_electrical_production(&self, data: &DataCache, average_temperature: f64) -> f64 {
        let production = data[self.assembler.assembler].energy_production(self.assembler.quality);
        if data[self.assembler.assembler].kind == EntityKind::Generator {
            production * self.generator_effectivity(data, average_temperature).unwrap_or(1.0)
        } else {
            production
        }
    }

    // ----------------------------------------------------------------- one assembler / beacon

    /// Watts of one assembler: its drain plus its consumption with the consumption multiplier.
    pub fn assembler_energy_consumption(&self, data: &DataCache) -> f64 {
        let assembler = &data[self.assembler.assembler];
        assembler.energy_drain
            + data.energy_consumption(self.assembler.assembler, self.assembler.quality)
                * self.consumption_multiplier(data)
    }

    /// Pollution per second of one assembler. C# does not compute it (several pollutants).
    pub fn assembler_pollution_production(&self) -> f64 {
        0.0
    }

    /// Watts of one beacon; 0 without a beacon or for one that is not electric.
    pub fn beacon_energy_consumption(&self, data: &DataCache) -> f64 {
        let Some(selected) = self.beacon else { return 0.0 };
        let beacon = &data[selected.beacon];
        if beacon.beacon().is_none() || beacon.energy_source != EnergySource::Electric {
            return 0.0;
        }
        beacon.energy_production(selected.quality) + beacon.energy_drain
    }

    /// Pollution per second of one beacon. C# does not compute it (several pollutants).
    pub fn beacon_pollution_production(&self) -> f64 {
        0.0
    }

    // ----------------------------------------------------------------- totals

    /// Crafts per rate unit of all assemblers together, one assembler per unit of the node.
    pub fn total_crafts(&self, data: &DataCache, rate_multiplier: f64) -> f64 {
        self.assembler_speed(data, rate_multiplier) * rate_multiplier / data[self.recipe.recipe].time
    }

    /// Fuel items per rate unit.
    pub fn total_assembler_fuel_consumption(&self, data: &DataCache, rate_multiplier: f64) -> f64 {
        if self.fuel.is_none() {
            return 0.0;
        }
        rate_multiplier * self.input_rate_for_fuel(data, rate_multiplier)
    }

    /// Watts of the solved number of assemblers. A fraction of an assembler of 5% or more
    /// counts as a whole one for the drain (full drain, partly working).
    pub fn total_assembler_electrical_consumption(&self, data: &DataCache, actual_set_value: f64) -> f64 {
        let assembler = &data[self.assembler.assembler];
        if assembler.energy_source != EnergySource::Electric {
            return 0.0;
        }
        let partial = actual_set_value % 1.0;
        let whole = actual_set_value - partial;
        let drained = whole + if partial < 0.05 { 0.0 } else { 1.0 };
        let consumption = data.energy_consumption(self.assembler.assembler, self.assembler.quality);
        drained * assembler.energy_drain + actual_set_value * consumption * self.consumption_multiplier(data)
    }

    /// Watts made by the solved number of generators at the incoming temperature.
    pub fn total_generator_electrical_production(
        &self,
        data: &DataCache,
        average_temperature: f64,
        actual_set_value: f64,
    ) -> f64 {
        self.generator_electrical_production(data, average_temperature) * actual_set_value
    }

    /// Beacons for the solved number of assemblers: the beacons per assembler for each whole
    /// assembler, with 0.2 of one enough for another row, plus the constant ones.
    pub fn total_beacons(&self, actual_set_value: f64) -> i32 {
        if self.beacon.is_none() {
            return 0;
        }
        let rows = f64::from((actual_set_value + 0.8) as i32);
        (rows * self.beacons_per_assembler + self.beacons_const).ceil() as i32
    }

    pub fn total_beacon_electrical_consumption(&self, data: &DataCache, actual_set_value: f64) -> f64 {
        if self.beacon.is_none() {
            return 0.0;
        }
        f64::from(self.total_beacons(actual_set_value)) * self.beacon_energy_consumption(data)
    }
}
