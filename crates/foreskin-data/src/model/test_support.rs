//! Hand-built caches for tests (cf. `ForemanTest/support/TestPrototypeFactory.cs`).

use super::{
    DataCache, EnergySource, Entity, EntityId, EntityKind, Group, Item, ItemId, Quality, QualityId, Recipe, RecipeId,
    Subgroup, SubgroupId,
};

/// A miniature preset: ore smelted into plates in a furnace, with one quality.
pub struct Smelting {
    pub cache: DataCache,
    pub subgroup: SubgroupId,
    pub ore: ItemId,
    pub plate: ItemId,
    pub recipe: RecipeId,
    pub furnace: EntityId,
    pub normal: QualityId,
}

pub fn smelting() -> Smelting {
    let mut cache = DataCache::new(true);
    let group = cache.insert_group(Group::new("production", "Production", "a"));
    let mut subgroup = Subgroup::new("smelting", "a");
    subgroup.group = Some(group);
    let subgroup = cache.insert_subgroup(subgroup);
    cache[group].subgroups.push(subgroup);

    let ore = cache.insert_item(Item::new("iron-ore", "Iron ore", subgroup, "a"));
    let plate = cache.insert_item(Item::new("iron-plate", "Iron plate", subgroup, "b"));
    let recipe = cache.insert_recipe(Recipe::new("iron-plate", "Iron plate", subgroup, "a"));
    cache.recipe_add_ingredient(recipe, ore, 1.0, f64::NAN, f64::NAN);
    cache.recipe_add_product(recipe, plate, 1.0, 1.0, f64::NAN);
    cache[ore].consumption_recipes.insert(recipe);
    cache[plate].production_recipes.insert(recipe);

    let furnace = cache.insert_entity(Entity::new(
        "stone-furnace",
        "Stone furnace",
        EntityKind::Assembler,
        EnergySource::Burner,
    ));
    cache.link_recipe_assembler(recipe, furnace);

    let normal = cache.insert_quality(Quality::new("normal", "Normal", "a"));
    cache.set_default_quality(normal);

    Smelting {
        cache,
        subgroup,
        ore,
        plate,
        recipe,
        furnace,
        normal,
    }
}
