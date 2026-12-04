//! Name-only snapshots of recipes and plant processes as stored in saves
//! (`RecipeShort.cs`, `PlantShort.cs`).

use super::{DataCache, DataObject, ItemId, PlantProcessId, RecipeId};

fn amount_of(amounts: &[(String, f64)], name: &str) -> Option<f64> {
    amounts.iter().find(|(n, _)| n == name).map(|(_, a)| *a)
}

fn same_names(a: &[(String, f64)], b: &[(String, f64)]) -> bool {
    a.len() == b.len() && a.iter().all(|(name, _)| amount_of(b, name).is_some())
}

/// Equality is C# `Equals`: name plus ingredients and products in order with amounts.
#[derive(Debug, Clone)]
pub struct RecipeShort {
    pub name: String,
    pub recipe_id: i64,
    pub is_missing: bool,
    pub ingredients: Vec<(String, f64)>,
    pub products: Vec<(String, f64)>,
}

impl PartialEq for RecipeShort {
    fn eq(&self, other: &Self) -> bool {
        // The id is not part of the identity.
        self.name == other.name && self.ingredients == other.ingredients && self.products == other.products
    }
}

impl RecipeShort {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            recipe_id: -1,
            is_missing: false,
            ingredients: Vec::new(),
            products: Vec::new(),
        }
    }

    pub fn from_recipe(cache: &DataCache, id: RecipeId) -> Self {
        let recipe = &cache[id];
        let named = |item: ItemId, amount: f64| (cache[item].name().to_string(), amount);
        Self {
            name: recipe.name().to_string(),
            recipe_id: recipe.recipe_id,
            is_missing: recipe.is_missing,
            ingredients: recipe.ingredients.iter().map(|i| named(i.item, i.amount)).collect(),
            products: recipe.products.iter().map(|p| named(p.item, p.amount)).collect(),
        }
    }

    /// C# `RecipeShortNaInPrComparer`: same name, ingredient names and product names.
    pub fn matches_names(&self, other: &RecipeShort) -> bool {
        self.name == other.name
            && same_names(&self.ingredients, &other.ingredients)
            && same_names(&self.products, &other.products)
    }

    /// C# `Equals(IRecipe)`, including its quirk: a recipe whose name or ingredient/product
    /// count differs counts as equal; only same-shaped recipes are compared in detail.
    pub fn equals_recipe(&self, cache: &DataCache, id: RecipeId) -> bool {
        let recipe = &cache[id];
        let similar = self.name == recipe.name()
            && self.ingredients.len() == recipe.ingredients.len()
            && self.products.len() == recipe.products.len();
        let same = |list: &[(String, f64)], item: ItemId, amount| amount_of(list, cache[item].name()) == Some(amount);
        let mut ingredients = recipe.ingredients.iter();
        let mut products = recipe.products.iter();
        !similar
            || (ingredients.all(|i| same(&self.ingredients, i.item, i.amount))
                && products.all(|p| same(&self.products, p.item, p.amount)))
    }
}

/// Equality is C# `Equals`: name plus products in order with amounts.
#[derive(Debug, Clone)]
pub struct PlantShort {
    pub name: String,
    pub plant_id: i64,
    pub is_missing: bool,
    pub products: Vec<(String, f64)>,
}

impl PartialEq for PlantShort {
    fn eq(&self, other: &Self) -> bool {
        // The id is not part of the identity.
        self.name == other.name && self.products == other.products
    }
}

impl PlantShort {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            plant_id: -1,
            is_missing: false,
            products: Vec::new(),
        }
    }

    pub fn from_process(cache: &DataCache, id: PlantProcessId) -> Self {
        let plant = &cache[id];
        Self {
            name: plant.name().to_string(),
            plant_id: plant.plant_id,
            is_missing: plant.is_missing,
            products: plant
                .products
                .iter()
                .map(|&(item, amount)| (cache[item].name().to_string(), amount))
                .collect(),
        }
    }

    /// C# `PlantShortNaInPrComparer`: same name and product names.
    pub fn matches_names(&self, other: &PlantShort) -> bool {
        self.name == other.name && same_names(&self.products, &other.products)
    }

    /// C# `Equals(IPlantProcess)`.
    pub fn equals_process(&self, cache: &DataCache, id: PlantProcessId) -> bool {
        let plant = &cache[id];
        self.name == plant.name()
            && self.products.len() == plant.products.len()
            && plant
                .products
                .iter()
                .all(|&(item, amount)| amount_of(&self.products, cache[item].name()) == Some(amount))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::test_support::smelting;

    #[test]
    fn recipe_short_snapshot_and_comparisons() {
        let s = smelting();
        let short = RecipeShort::from_recipe(&s.cache, s.recipe);
        assert_eq!(short.name, "iron-plate");
        assert_eq!(short.recipe_id, s.cache[s.recipe].recipe_id);
        assert_eq!(short.ingredients, [("iron-ore".to_string(), 1.0)]);
        assert!(short.equals_recipe(&s.cache, s.recipe));

        let mut other = short.clone();
        other.recipe_id = -1;
        assert_eq!(short, other);
        other.ingredients[0].1 = 2.0;
        assert_ne!(short, other);
        assert!(short.matches_names(&other));
        assert!(!other.equals_recipe(&s.cache, s.recipe));
        // quirk: differently shaped recipes report equal
        assert!(RecipeShort::new("something-else").equals_recipe(&s.cache, s.recipe));
        assert_eq!(RecipeShort::new("x").recipe_id, -1);
    }

    #[test]
    fn plant_short_equality_ignores_id() {
        let mut a = PlantShort::new("tree");
        a.products.push(("wood".to_string(), 4.0));
        let mut b = a.clone();
        b.plant_id = 7;
        assert_eq!(a, b);
        b.products[0].1 = 5.0;
        assert_ne!(a, b);
        assert!(a.matches_names(&b));
    }
}
