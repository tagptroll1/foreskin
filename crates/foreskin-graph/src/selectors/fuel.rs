//! Which fuel a burner starts with (`FuelSelector.cs`).

use foreskin_data::model::{DataCache, DataObject, EntityId, ItemId};

/// Remembers the fuels in use, most recent last, to break ties between equally good ones.
#[derive(Debug, Clone, Default)]
pub struct FuelSelector {
    fuel_priority: Vec<ItemId>,
}

impl FuelSelector {
    pub fn new() -> Self {
        Self::default()
    }

    /// From least to most preferred.
    pub fn fuel_priority(&self) -> &[ItemId] {
        &self.fuel_priority
    }

    pub fn load_fuel_priority(&mut self, fuels: &[ItemId]) {
        for &fuel in fuels {
            self.use_fuel(Some(fuel));
        }
    }

    pub fn clear_fuels(&mut self) {
        self.fuel_priority.clear();
    }

    /// Makes `fuel` the most preferred one.
    pub fn use_fuel(&mut self, fuel: Option<ItemId>) {
        let Some(fuel) = fuel else { return };
        self.fuel_priority.retain(|&f| f != fuel);
        self.fuel_priority.push(fuel);
    }

    /// The best fuel of a burner, which then counts as used. Fuels rank by: available, a
    /// recipe that is enabled, a recipe that is available, a recipe with an enabled assembler,
    /// any recipe, then recent use. `None` for assemblers that do not burn or have no fuel.
    pub fn get_fuel(&mut self, data: &DataCache, assembler: Option<EntityId>) -> Option<ItemId> {
        let assembler = &data[assembler?];
        if !assembler.is_burner() {
            return None;
        }

        let rank = |fuel: ItemId| {
            let item = &data[fuel];
            let recipes = || item.production_recipes.iter();
            (
                item.available,
                recipes().any(|r| data[r].enabled()),
                recipes().any(|r| data[r].available),
                recipes().any(|r| data[r].assemblers.iter().any(|a| data[a].enabled())),
                !item.production_recipes.is_empty(),
                // C# `IndexOf` is -1 for fuels never used.
                self.fuel_priority
                    .iter()
                    .position(|&f| f == fuel)
                    .map_or(-1, |i| i as i64),
            )
        };
        // `OrderBy(..).LastOrDefault()`: the highest rank, the last of equal ones.
        let fuel = assembler
            .fuels
            .iter()
            .reduce(|best, fuel| if rank(fuel) >= rank(best) { fuel } else { best });
        self.use_fuel(fuel);
        fuel
    }
}

#[cfg(test)]
mod tests {
    use foreskin_data::model::{EnergySource, Entity, EntityKind, Item, Recipe};

    use super::*;
    use crate::test_util::TestContext;

    fn burner(ctx: &mut TestContext, fuels: &[ItemId]) -> EntityId {
        let mut entity = Entity::new("burner", "burner", EntityKind::Assembler, EnergySource::Burner);
        entity.available_override = true;
        for &fuel in fuels {
            entity.fuels.insert(fuel);
        }
        ctx.data.insert_entity(entity)
    }

    fn fuel_item(ctx: &mut TestContext, name: &str) -> ItemId {
        ctx.data.insert_item(Item::new(name, name, ctx.subgroup, "z"))
    }

    /// A recipe producing `item`, enabled / available as requested, with or without a made-in
    /// assembler.
    fn produce(ctx: &mut TestContext, item: ItemId, enabled: bool, available: bool, assembler: bool) {
        let name = format!("make-{}", ctx.data[item].name());
        let mut recipe = Recipe::new(&name, &name, ctx.subgroup, "z");
        recipe.available = available;
        recipe.set_enabled(enabled);
        let recipe = ctx.data.insert_recipe(recipe);
        ctx.data.recipe_add_product(recipe, item, 1.0, 0.0, f64::NAN);
        ctx.data[item].production_recipes.insert(recipe);
        if assembler {
            let made_in = ctx.assembler("made-in");
            ctx.data.link_recipe_assembler(recipe, made_in);
        }
    }

    #[test]
    fn non_burners_have_no_fuel() {
        let mut ctx = TestContext::new();
        let electric = ctx.assembler("electric");
        let mut selector = FuelSelector::new();
        assert_eq!(selector.get_fuel(&ctx.data, Some(electric)), None);
        assert_eq!(selector.get_fuel(&ctx.data, None), None);
        assert!(selector.fuel_priority().is_empty());
    }

    #[test]
    fn ranks_by_availability_then_recipes_then_recent_use() {
        let mut ctx = TestContext::new();
        let (coal, wood, solid, rocket) = (
            fuel_item(&mut ctx, "coal"),
            fuel_item(&mut ctx, "wood"),
            fuel_item(&mut ctx, "solid-fuel"),
            fuel_item(&mut ctx, "rocket-fuel"),
        );
        let entity = burner(&mut ctx, &[coal, wood, solid, rocket]);
        let mut selector = FuelSelector::new();

        // Nothing makes any fuel: all equal, the last listed wins.
        assert_eq!(selector.get_fuel(&ctx.data, Some(entity)), Some(rocket));
        assert_eq!(selector.fuel_priority(), [rocket]);

        // A craftable (enabled, available, with an assembler) fuel beats a used one.
        produce(&mut ctx, coal, true, true, true);
        assert_eq!(selector.get_fuel(&ctx.data, Some(entity)), Some(coal));
        // Recipes without an enabled assembler, or a disabled recipe, rank lower.
        produce(&mut ctx, wood, true, true, false);
        produce(&mut ctx, solid, false, true, true);
        assert_eq!(selector.get_fuel(&ctx.data, Some(entity)), Some(coal));

        // Unavailable item ranks below everything available.
        ctx.data[coal].available = false;
        assert_eq!(selector.get_fuel(&ctx.data, Some(entity)), Some(wood));
        assert_eq!(selector.fuel_priority().last(), Some(&wood));
    }

    #[test]
    fn equal_fuels_prefer_the_most_recently_used() {
        let mut ctx = TestContext::new();
        let (a, b, c) = (
            fuel_item(&mut ctx, "a"),
            fuel_item(&mut ctx, "b"),
            fuel_item(&mut ctx, "c"),
        );
        let entity = burner(&mut ctx, &[a, b, c]);
        let mut selector = FuelSelector::new();
        selector.load_fuel_priority(&[b, a, b]);
        assert_eq!(selector.fuel_priority(), [a, b]);
        assert_eq!(selector.get_fuel(&ctx.data, Some(entity)), Some(b));
        selector.use_fuel(Some(a));
        assert_eq!(selector.get_fuel(&ctx.data, Some(entity)), Some(a));
        selector.use_fuel(None);
        selector.clear_fuels();
        assert!(selector.fuel_priority().is_empty());
        // Never-used fuels rank at -1: the last listed wins again.
        assert_eq!(selector.get_fuel(&ctx.data, Some(entity)), Some(c));
    }

    #[test]
    fn burner_without_fuels_has_none() {
        let mut ctx = TestContext::new();
        let entity = burner(&mut ctx, &[]);
        assert_eq!(FuelSelector::new().get_fuel(&ctx.data, Some(entity)), None);
    }
}
