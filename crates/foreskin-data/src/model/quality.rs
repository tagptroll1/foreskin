//! Quality tiers (`Quality.cs`).

use super::object::impl_data_object;
use super::{IdSet, ItemId, ObjectBase, QualityId, TechnologyId};

#[derive(Debug, Clone)]
pub struct Quality {
    pub base: ObjectBase,
    pub available: bool,
    pub is_missing: bool,
    pub next: Option<QualityId>,
    pub prev: Option<QualityId>,
    /// Chance to roll on to `next`.
    pub next_probability: f64,
    /// "Power" of the quality, drives module and beacon scaling.
    pub level: i32,
    pub beacon_power_multiplier: f64,
    pub mining_drill_resource_drain_multiplier: f64,
    pub unlock_technologies: IdSet<TechnologyId>,
    pub unlock_science_packs: Vec<Vec<ItemId>>,
}

impl Quality {
    pub fn new(name: impl Into<String>, friendly_name: impl Into<String>, order: &str) -> Self {
        Self {
            base: ObjectBase::new(name, friendly_name, order),
            available: true,
            is_missing: false,
            next: None,
            prev: None,
            next_probability: 0.0,
            level: 0,
            beacon_power_multiplier: 1.0,
            mining_drill_resource_drain_multiplier: 1.0,
            unlock_technologies: IdSet::default(),
            unlock_science_packs: Vec::new(),
        }
    }
}

impl_data_object!(Quality);
