//! Constants and name filters applied while loading (`DataCacheFluidLimits.cs`,
//! `DataCacheRecipeFilters.cs`). The C# regexes are plain prefix/suffix tests.

pub mod fluid_limits {
    pub const MAX_TEMP: f64 = 10_000_000.0;
    pub const MIN_TEMP: f64 = -MAX_TEMP;
}

/// Barrelling / packing recipes hidden by the recipe white and black lists.
pub fn is_recipe_filtered(recipe_name: &str) -> bool {
    let white_listed = recipe_name == "empty-barrel";
    !white_listed
        && (recipe_name.ends_with("-barrel")
            || recipe_name.starts_with("deadlock-packrecipe-")
            || recipe_name.starts_with("deadlock-unpackrecipe-")
            || recipe_name == "deadlock-plastic-packaging")
}

/// Barrel recycling: a one-in one-out recipe producing `product` from a `*-barrel` item.
pub fn is_recycling_recipe_filtered(product: &str, ingredient: &str) -> bool {
    product == "barrel" && ingredient.ends_with("-barrel")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn barrel_filters() {
        assert!(is_recipe_filtered("fill-water-barrel"));
        assert!(is_recipe_filtered("deadlock-packrecipe-iron"));
        assert!(is_recipe_filtered("deadlock-unpackrecipe-iron"));
        assert!(is_recipe_filtered("deadlock-plastic-packaging"));
        assert!(!is_recipe_filtered("empty-barrel"));
        assert!(!is_recipe_filtered("barrel"));
        assert!(!is_recipe_filtered("deadlock-plastic-packaging-2"));
        assert!(is_recycling_recipe_filtered("barrel", "water-barrel"));
        assert!(!is_recycling_recipe_filtered("iron-plate", "water-barrel"));
    }
}
