//! Items and fluids (`Item.cs`, `Fluid.cs`).

use std::collections::HashMap;

use super::object::impl_data_object;
use super::{
    EntityId, FRange, IdSet, ItemId, ObjectBase, PlantProcessId, QualityId, RecipeId, SubgroupId, TechnologyId,
};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct FluidData {
    pub is_temperature_dependent: bool,
    pub default_temperature: f64,
    pub specific_heat_capacity: f64,
    pub gas_temperature: f64,
    pub max_temperature: f64,
}

#[derive(Debug, Clone)]
pub struct Item {
    pub base: ObjectBase,
    pub available: bool,
    pub subgroup: SubgroupId,
    /// `Some` for fluids.
    pub fluid: Option<FluidData>,
    pub is_missing: bool,

    pub stack_size: i32,
    pub weight: f64,
    pub ingredient_to_weight_coefficient: f64,
    pub fuel_value: f64,
    pub pollution_multiplier: f64,

    pub burn_result: Option<ItemId>,
    pub plant_result: Option<PlantProcessId>,
    pub spoil_result: Option<ItemId>,
    pub fuel_origin: Option<ItemId>,
    pub plant_origins: IdSet<ItemId>,
    pub spoil_origins: IdSet<ItemId>,
    /// Seconds, per quality.
    pub spoilage_times: HashMap<QualityId, f64>,

    pub production_recipes: IdSet<RecipeId>,
    pub consumption_recipes: IdSet<RecipeId>,
    pub consumption_technologies: IdSet<TechnologyId>,
    pub fuels_entities: IdSet<EntityId>,
}

impl Item {
    pub fn new(name: impl Into<String>, friendly_name: impl Into<String>, subgroup: SubgroupId, order: &str) -> Self {
        Self {
            base: ObjectBase::new(name, friendly_name, order),
            available: true,
            subgroup,
            fluid: None,
            is_missing: false,
            stack_size: 1,
            // C# assigns the float literal 0.01f to a double.
            weight: f64::from(0.01_f32),
            ingredient_to_weight_coefficient: 1.0,
            // Non-zero so missing / non-fuel items used as fuel cannot overflow.
            fuel_value: 1.0,
            pollution_multiplier: 1.0,
            burn_result: None,
            plant_result: None,
            spoil_result: None,
            fuel_origin: None,
            plant_origins: IdSet::default(),
            spoil_origins: IdSet::default(),
            spoilage_times: HashMap::new(),
            production_recipes: IdSet::default(),
            consumption_recipes: IdSet::default(),
            consumption_technologies: IdSet::default(),
            fuels_entities: IdSet::default(),
        }
    }

    pub fn new_fluid(
        name: impl Into<String>,
        friendly_name: impl Into<String>,
        subgroup: SubgroupId,
        order: &str,
    ) -> Self {
        Self {
            fluid: Some(FluidData::default()),
            ..Self::new(name, friendly_name, subgroup, order)
        }
    }

    pub fn is_fluid(&self) -> bool {
        self.fluid.is_some()
    }

    /// Seconds; 1 when unknown for this quality.
    pub fn spoilage_time(&self, quality: QualityId) -> f64 {
        self.spoilage_times.get(&quality).copied().unwrap_or(1.0)
    }

    /// Fluid name with its accepted temperature range, e.g. `Steam (min 500°c)`.
    pub fn temperature_range_friendly_name(&self, range: FRange) -> String {
        let name = self.base.friendly_name();
        if range.ignore {
            return name.to_string();
        }
        let include_min = range.min >= f64::MIN;
        let include_max = range.max <= f64::MAX;
        let (min, max) = (whole(range.min), whole(range.max));
        if range.min == range.max {
            format!("{name} ({min}°c)")
        } else if include_min && include_max {
            format!("{name} ({min}-{max}°c)")
        } else if include_min {
            format!("{name} (min {min}°c)")
        } else if include_max {
            format!("{name} (max {max}°c)")
        } else {
            format!("{name}(any°)")
        }
    }

    pub fn temperature_friendly_name(&self, temperature: f64) -> String {
        format!("{} ({}°c)", self.base.friendly_name(), whole(temperature))
    }
}

/// .NET `ToString("0")`: rounds half away from zero (Rust's `{:.0}` rounds half to even).
fn whole(value: f64) -> String {
    format!("{:.0}", value.round())
}

impl_data_object!(Item);

#[cfg(test)]
mod tests {
    use super::*;

    fn steam() -> Item {
        Item::new_fluid("steam", "Steam", SubgroupId(0), "a")
    }

    #[test]
    fn defaults_match_item_prototype() {
        let item = Item::new("a", "A", SubgroupId(0), "a");
        assert_eq!(item.stack_size, 1);
        assert_eq!(item.weight, 0.009_999_999_776_482_582);
        assert_eq!(item.fuel_value, 1.0);
        assert_eq!(item.pollution_multiplier, 1.0);
        assert_eq!(item.spoilage_time(QualityId(0)), 1.0);
        assert!(!item.is_fluid());
    }

    #[test]
    fn temperature_names() {
        let s = steam();
        let name = |min, max| s.temperature_range_friendly_name(FRange::new(min, max));
        assert_eq!(name(165.0, 165.0), "Steam (165°c)");
        assert_eq!(name(100.0, 500.0), "Steam (100-500°c)");
        assert_eq!(name(100.0, f64::INFINITY), "Steam (min 100°c)");
        assert_eq!(name(f64::NEG_INFINITY, 500.0), "Steam (max 500°c)");
        assert_eq!(name(f64::NEG_INFINITY, f64::INFINITY), "Steam(any°)");
        assert_eq!(s.temperature_range_friendly_name(FRange::ignored()), "Steam");
        assert_eq!(s.temperature_friendly_name(2.5), "Steam (3°c)");
    }
}
