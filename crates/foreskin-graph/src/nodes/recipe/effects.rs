//! What modules and beacons do to a recipe node: the speed, productivity, consumption,
//! pollution and quality multipliers.
//!
//! Module bonuses scale with the module's quality. Beacon modules count with the beacons'
//! transmission: effectivity at the beacon count, times the beacon count.

use foreskin_data::model::{DataCache, EntityKind, Module};

use super::RecipeNode;

/// The C# literal `0.2f`, widened to a double: the floor of the speed, consumption and
/// pollution multipliers.
const MIN_MULTIPLIER: f64 = 0.2_f32 as f64;

impl RecipeNode {
    /// Effectivity of the selected beacon at its count, times the count; 0 without a beacon.
    pub(super) fn beacon_transmission(&self, data: &DataCache) -> f64 {
        let Some(selected) = self.beacon else { return 0.0 };
        let Some(beacon) = data[selected.beacon].beacon() else {
            return 0.0;
        };
        beacon.effectivity(data[selected.quality].level, self.beacon_count) * self.beacon_count
    }

    /// `start` plus every module's bonus; beacon modules scaled by the beacon transmission.
    fn module_sum(&self, data: &DataCache, start: f64, bonus: impl Fn(&Module, i32) -> f64) -> f64 {
        let transmission = self.beacon_transmission(data);
        let mut sum = start;
        for pair in &self.assembler_modules {
            sum += bonus(&data[pair.module], data[pair.quality].level);
        }
        for pair in &self.beacon_modules {
            sum += bonus(&data[pair.module], data[pair.quality].level) * transmission;
        }
        sum
    }

    /// 1 plus the speed bonuses, at least 0.2. A rocket silo is fixed so that its building
    /// count is the number of rockets launched per rate unit, whatever the unit.
    pub fn speed_multiplier(&self, data: &DataCache, rate_multiplier: f64) -> f64 {
        if data[self.assembler.assembler].kind == EntityKind::Rocket {
            return 1.0 / rate_multiplier;
        }
        self.module_sum(data, 1.0, Module::speed_bonus).max(MIN_MULTIPLIER)
    }

    /// The productivity bonus itself (starts at the assembler's base plus the extra bonus, not
    /// at 1), at least 0 and at most the recipe's maximum.
    pub fn productivity_bonus(&self, data: &DataCache) -> f64 {
        let base = data[self.assembler.assembler]
            .assembler()
            .map_or(0.0, |a| a.base_productivity_bonus);
        self.module_sum(data, base + self.extra_productivity_bonus, Module::productivity_bonus)
            .max(0.0)
            .min(data[self.recipe.recipe].max_productivity_bonus)
    }

    /// 1 plus the consumption bonuses, at least 0.2.
    pub fn consumption_multiplier(&self, data: &DataCache) -> f64 {
        self.module_sum(data, 1.0, Module::consumption_bonus)
            .max(MIN_MULTIPLIER)
    }

    /// 1 plus the pollution bonuses, at least 0.2.
    pub fn pollution_multiplier(&self, data: &DataCache) -> f64 {
        self.module_sum(data, 1.0, Module::pollution_bonus).max(MIN_MULTIPLIER)
    }

    /// The chance of a better quality: the sum of the quality bonuses, from 0 (not 1), at
    /// least 0.
    pub fn quality_multiplier(&self, data: &DataCache) -> f64 {
        self.module_sum(data, 0.0, Module::quality_bonus).max(0.0)
    }
}
