//! Modules (`Module.cs`).

use super::object::impl_data_object;
use super::{EntityId, IdSet, ObjectBase, RecipeId};

#[derive(Debug, Clone)]
pub struct Module {
    pub base: ObjectBase,
    pub is_missing: bool,

    pub speed: f64,
    pub productivity: f64,
    pub consumption: f64,
    pub pollution: f64,
    pub quality: f64,

    pub category: String,
    pub tier: i32,

    pub recipes: IdSet<RecipeId>,
    pub assemblers: IdSet<EntityId>,
    pub beacons: IdSet<EntityId>,
    /// Enabled recipes as of the last `DataCache::update_module_availabilities`.
    pub available_recipes: Option<IdSet<RecipeId>>,
}

impl Module {
    pub fn new(name: impl Into<String>, friendly_name: impl Into<String>) -> Self {
        Self {
            base: ObjectBase::new(name, friendly_name, "-"),
            is_missing: false,
            speed: 0.0,
            productivity: 0.0,
            consumption: 0.0,
            pollution: 0.0,
            quality: 0.0,
            category: String::new(),
            tier: 0,
            recipes: IdSet::default(),
            assemblers: IdSet::default(),
            beacons: IdSet::default(),
            available_recipes: None,
        }
    }

    // Quality only improves the beneficial side of each effect.

    pub fn speed_bonus(&self, quality_level: i32) -> f64 {
        scale(self.speed, self.speed <= 0.0, quality_level)
    }

    pub fn productivity_bonus(&self, quality_level: i32) -> f64 {
        scale(self.productivity, self.productivity <= 0.0, quality_level)
    }

    pub fn consumption_bonus(&self, quality_level: i32) -> f64 {
        scale(self.consumption, self.consumption >= 0.0, quality_level)
    }

    pub fn pollution_bonus(&self, quality_level: i32) -> f64 {
        scale(self.pollution, self.pollution >= 0.0, quality_level)
    }

    pub fn quality_bonus(&self, quality_level: i32) -> f64 {
        scale(self.quality, self.quality <= 0.0, quality_level)
    }
}

/// +30% per quality level, truncated to two decimals.
fn scale(bonus: f64, is_penalty: bool, quality_level: i32) -> f64 {
    if is_penalty || quality_level == 0 {
        bonus
    } else {
        (bonus * (1.0 + f64::from(quality_level) * 0.3) * 100.0).trunc() / 100.0
    }
}

impl_data_object!(Module);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_scales_only_beneficial_effects() {
        let mut module = Module::new("m", "M");
        module.speed = 0.5;
        module.productivity = 0.04;
        module.consumption = 0.7;
        module.pollution = 0.1;
        module.quality = -0.025;
        assert_eq!(module.speed_bonus(0), 0.5);
        // 0.5 * 1.3 = 0.65
        assert_eq!(module.speed_bonus(1), 0.65);
        // 0.5 * 2.5 = 1.25
        assert_eq!(module.speed_bonus(5), 1.25);
        // 0.04 * 1.3 = 0.052, truncated
        assert_eq!(module.productivity_bonus(1), 0.05);
        // penalties are unchanged
        assert_eq!(module.consumption_bonus(5), 0.7);
        assert_eq!(module.pollution_bonus(5), 0.1);
        assert_eq!(module.quality_bonus(5), -0.025);
    }

    #[test]
    fn negative_consumption_and_pollution_improve() {
        let mut module = Module::new("m", "M");
        module.consumption = -0.3;
        module.pollution = -0.15;
        module.quality = 0.025;
        // -0.3 * 1.6 = -0.48
        assert_eq!(module.consumption_bonus(2), -0.48);
        // -0.15 * 1.3 = -0.195, truncated toward zero
        assert_eq!(module.pollution_bonus(1), -0.19);
        // 0.025 * 1.9 = 0.0475, truncated
        assert_eq!(module.quality_bonus(3), 0.04);
    }
}
