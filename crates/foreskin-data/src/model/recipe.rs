//! Recipes and temperature ranges (`Recipe.cs`).

use std::sync::atomic::{AtomicI64, Ordering};

use super::object::impl_data_object;
use super::{EntityId, IdSet, ItemId, ModuleId, ObjectBase, SubgroupId, TechnologyId};

/// Temperature range. `min <= max` is deliberately not enforced: intersecting disjoint ranges
/// yields an inverted range that no temperature satisfies.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FRange {
    pub min: f64,
    pub max: f64,
    pub ignore: bool,
}

impl FRange {
    pub const fn new(min: f64, max: f64) -> Self {
        Self {
            min,
            max,
            ignore: false,
        }
    }

    pub const fn ignored() -> Self {
        Self {
            min: 0.0,
            max: 0.0,
            ignore: true,
        }
    }

    pub fn contains(&self, value: f64) -> bool {
        self.ignore
            || value.is_nan()
            || ((self.min.is_nan() || value >= self.min) && (self.max.is_nan() || value <= self.max))
    }

    pub fn contains_range(&self, range: FRange) -> bool {
        self.ignore
            || range.ignore
            || ((self.min.is_nan() || range.min.is_nan() || self.min <= range.min)
                && (self.max.is_nan() || range.max.is_nan() || self.max >= range.max))
    }

    pub fn is_point(&self) -> bool {
        self.ignore || self.min == self.max
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ingredient {
    pub item: ItemId,
    pub amount: f64,
    /// Accepted temperatures (NaN bounds for solid items).
    pub temperature: FRange,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Product {
    pub item: ItemId,
    pub amount: f64,
    /// Part of the output that productivity multiplies.
    pub productivity_amount: f64,
    /// Output temperature (NaN for solid items).
    pub temperature: f64,
}

impl Product {
    /// Output per craft with the given productivity bonus.
    pub fn amount_with_productivity(&self, productivity_bonus: f64) -> f64 {
        self.amount + self.productivity_amount * productivity_bonus
    }
}

#[derive(Debug, Clone)]
pub struct Recipe {
    pub base: ObjectBase,
    pub available: bool,
    pub subgroup: SubgroupId,
    /// Process-wide unique id, written to saves to link nodes to recipes.
    pub recipe_id: i64,
    pub time: f64,
    pub is_missing: bool,
    pub has_productivity_research: bool,

    pub allow_consumption_bonus: bool,
    pub allow_speed_bonus: bool,
    pub allow_productivity_bonus: bool,
    pub allow_pollution_bonus: bool,
    pub allow_quality_bonus: bool,
    pub max_productivity_bonus: f64,

    /// One entry per item, in order of first addition.
    pub ingredients: Vec<Ingredient>,
    /// One entry per item, in order of first addition.
    pub products: Vec<Product>,

    pub assemblers: IdSet<EntityId>,
    pub assembler_modules: IdSet<ModuleId>,
    pub beacon_modules: IdSet<ModuleId>,
    pub unlock_technologies: IdSet<TechnologyId>,
    /// Alternative minimal science pack sets that unlock this recipe.
    pub unlock_science_packs: Vec<Vec<ItemId>>,
    /// All categories (primary, additional and exported `crafting_categories`).
    pub crafting_category_keys: Vec<String>,

    pub hide_from_player_crafting: bool,
    /// `recipe.hidden` in the export: starts disabled, the user can enable it in the chooser.
    pub hidden_in_game: bool,
    /// The export lists an entity for one of the recipe's crafting categories.
    pub has_crafting_machine_in_preset: bool,
}

static NEXT_RECIPE_ID: AtomicI64 = AtomicI64::new(0);

impl Recipe {
    pub fn new(name: impl Into<String>, friendly_name: impl Into<String>, subgroup: SubgroupId, order: &str) -> Self {
        Self {
            base: ObjectBase::new(name, friendly_name, order),
            available: true,
            subgroup,
            recipe_id: NEXT_RECIPE_ID.fetch_add(1, Ordering::Relaxed),
            time: 0.5,
            is_missing: false,
            has_productivity_research: false,
            allow_consumption_bonus: true,
            allow_speed_bonus: true,
            allow_productivity_bonus: true,
            allow_pollution_bonus: true,
            allow_quality_bonus: true,
            max_productivity_bonus: 1000.0,
            ingredients: Vec::new(),
            products: Vec::new(),
            assemblers: IdSet::default(),
            assembler_modules: IdSet::default(),
            beacon_modules: IdSet::default(),
            unlock_technologies: IdSet::default(),
            unlock_science_packs: Vec::new(),
            crafting_category_keys: Vec::new(),
            hide_from_player_crafting: false,
            hidden_in_game: false,
            has_crafting_machine_in_preset: false,
        }
    }

    pub fn ingredient(&self, item: ItemId) -> Option<&Ingredient> {
        self.ingredients.iter().find(|i| i.item == item)
    }

    pub fn product(&self, item: ItemId) -> Option<&Product> {
        self.products.iter().find(|p| p.item == item)
    }

    pub fn delete_ingredient(&mut self, item: ItemId) {
        self.ingredients.retain(|i| i.item != item);
    }

    pub fn delete_product(&mut self, item: ItemId) {
        self.products.retain(|p| p.item != item);
    }
}

impl_data_object!(Recipe);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_contains() {
        let range = FRange::new(10.0, 20.0);
        assert!(range.contains(10.0) && range.contains(20.0) && range.contains(f64::NAN));
        assert!(!range.contains(20.5));
        assert!(range.contains_range(FRange::new(12.0, 18.0)));
        assert!(!range.contains_range(FRange::new(5.0, 18.0)));
        assert!(range.contains_range(FRange::new(f64::NAN, f64::NAN)));
        assert!(FRange::new(f64::NAN, 20.0).contains(-1000.0));
        assert!(!FRange::new(10.0, 8.0).contains(9.0));
        assert!(FRange::ignored().contains(1e9));
        assert!(!range.is_point());
        assert!(FRange::new(5.0, 5.0).is_point());
    }

    #[test]
    fn product_amount_with_productivity() {
        let product = Product {
            item: ItemId(0),
            amount: 41.0,
            productivity_amount: 1.0,
            temperature: f64::NAN,
        };
        // 41 + 1 * 0.4: only the productivity part is multiplied.
        assert_eq!(product.amount_with_productivity(0.4), 41.4);
        assert_eq!(product.amount_with_productivity(0.0), 41.0);
    }

    #[test]
    fn recipe_ids_are_unique() {
        let a = Recipe::new("a", "A", SubgroupId(0), "a");
        let b = Recipe::new("a", "A", SubgroupId(0), "a");
        assert_ne!(a.recipe_id, b.recipe_id);
        assert_eq!(a.time, 0.5);
        assert_eq!(a.max_productivity_bonus, 1000.0);
    }
}
