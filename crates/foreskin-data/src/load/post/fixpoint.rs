//! Propagates recipe and item availability (`ItemAvailabilityFixpoint.cs`). Items that only
//! exist as spoil or plant results stay available while their origin is.

use std::collections::HashSet;

use super::{item_ids, recipe_ids};
use crate::model::{DataCache, DataObject, ItemId, RecipeId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixpointOutcome {
    pub iterations: u32,
    /// The rules kept flipping items; the stable rules were applied once instead.
    pub detected_cycle: bool,
}

pub fn run_item_availability_fixpoint(cache: &mut DataCache) -> FixpointOutcome {
    let mut outcome = FixpointOutcome {
        iterations: 0,
        detected_cycle: false,
    };
    let recipes = recipe_ids(cache);
    let items = item_ids(cache);
    let mut seen = HashSet::new();

    loop {
        let mut clean = true;
        outcome.iterations += 1;

        // Each pass sees the changes made earlier in the same pass, as the lazy C# queries do.
        for &id in &recipes {
            if cache[id].available && !has_usable_assembler(cache, id) {
                cache[id].available = false;
                clean = false;
            }
        }

        for &id in &items {
            if !cache[id].available || has_viable_production(cache, id) || should_remain_available(cache, id) {
                continue;
            }
            cache[id].available = false;
            clean = false;
            for recipe in cache[id].consumption_recipes.as_slice().to_vec() {
                cache[recipe].available = false;
            }
        }

        for &id in &items {
            if !cache[id].available && is_useful_via_spoil_or_plant(cache, id) {
                cache[id].available = true;
                clean = false;
            }
        }

        if clean {
            return outcome;
        }

        let signature: Vec<bool> = items.iter().map(|&i| cache[i].available).collect();
        if !seen.insert(signature) {
            outcome.detected_cycle = true;
            log::error!(
                "Item availability fixpoint cycle detected after {} iterations; applying stable spoil/plant and consumption rules.",
                outcome.iterations
            );
            apply_stable_item_availability(cache, &items);
            return outcome;
        }
    }
}

fn has_usable_assembler(cache: &DataCache, recipe: RecipeId) -> bool {
    cache[recipe]
        .assemblers
        .iter()
        .any(|a| a == cache.player_assembler() || a == cache.rocket_assembler() || cache.is_entity_available(a))
}

/// Some available recipe makes the item out of something else than just itself.
fn has_viable_production(cache: &DataCache, item: ItemId) -> bool {
    cache[item].production_recipes.iter().any(|r| {
        let recipe = &cache[r];
        recipe.available && !(recipe.ingredients.len() == 1 && recipe.ingredients[0].item == item)
    })
}

fn has_useful_consumption(cache: &DataCache, item: ItemId) -> bool {
    cache[item].consumption_recipes.iter().any(|r| {
        let recipe = &cache[r];
        recipe.available
            && (recipe.ingredients.len() > 1
                || recipe.products.len() > 1
                || (recipe.products.len() == 1 && recipe.products[0].item != item))
    })
}

fn is_useful_via_spoil_or_plant(cache: &DataCache, item: ItemId) -> bool {
    let item = &cache[item];
    let mut origins = item.spoil_origins.iter().chain(item.plant_origins.iter());
    origins.any(|origin| cache[origin].available)
}

/// Whether an item without viable production is still worth listing.
pub fn should_remain_available(cache: &DataCache, item: ItemId) -> bool {
    cache[item].name().starts_with("§§")
        || has_useful_consumption(cache, item)
        || is_useful_via_spoil_or_plant(cache, item)
}

fn apply_stable_item_availability(cache: &mut DataCache, items: &[ItemId]) {
    for &id in items {
        let available = has_viable_production(cache, id) || should_remain_available(cache, id);
        cache[id].available = available;
    }
}

#[cfg(test)]
mod tests {
    //! `DataCacheAvailabilityFixpointTests.cs`.

    use super::*;
    use crate::model::{EnergySource, Entity, EntityKind, Item, Quality, Recipe, Subgroup, SubgroupId};

    fn cache() -> (DataCache, SubgroupId) {
        let mut cache = DataCache::new(false);
        let subgroup = cache.insert_subgroup(Subgroup::new("test", "a"));
        (cache, subgroup)
    }

    fn item(cache: &mut DataCache, subgroup: SubgroupId, name: &str) -> ItemId {
        cache.insert_item(Item::new(name, name, subgroup, "a"))
    }

    #[test]
    fn spoil_result_stays_available_without_cycling() {
        let (mut cache, subgroup) = cache();
        let fresh = item(&mut cache, subgroup, "fresh-fish");
        let spoiled = item(&mut cache, subgroup, "spoiled-fish");
        cache[spoiled].spoil_origins.insert(fresh);

        let mut assembler = Entity::new("a", "A", EntityKind::Assembler, EnergySource::Electric);
        assembler.available_override = true;
        let assembler = cache.insert_entity(assembler);

        let make = cache.insert_recipe(Recipe::new("make-fresh-fish", "Catch", subgroup, "z"));
        cache.recipe_add_product(make, fresh, 1.0, 0.0, f64::NAN);
        cache[fresh].production_recipes.insert(make);
        cache.link_recipe_assembler(make, assembler);

        let burn = cache.insert_recipe(Recipe::new("burn-spoiled-fish", "Burn", subgroup, "z"));
        cache.recipe_add_ingredient(burn, spoiled, 1.0, f64::NAN, f64::NAN);
        cache[spoiled].consumption_recipes.insert(burn);
        cache.link_recipe_assembler(burn, assembler);

        let outcome = run_item_availability_fixpoint(&mut cache);

        assert!(cache[spoiled].available);
        assert!(!outcome.detected_cycle);
        assert!(outcome.iterations <= 4, "{outcome:?}");
    }

    #[test]
    fn should_remain_available_includes_spoil_and_plant_origins() {
        let (mut cache, subgroup) = cache();
        let origin = item(&mut cache, subgroup, "origin");
        let spoil = item(&mut cache, subgroup, "spoil-result");
        let plant = item(&mut cache, subgroup, "plant-result");
        assert!(!should_remain_available(&cache, spoil));
        cache[spoil].spoil_origins.insert(origin);
        cache[plant].plant_origins.insert(origin);
        assert!(should_remain_available(&cache, spoil));
        assert!(should_remain_available(&cache, plant));
    }

    /// The loop half of `PostProcessQuality_CyclicNextQuality_DoesNotHang`.
    #[test]
    fn cyclic_quality_chain_does_not_hang() {
        let mut cache = DataCache::new(false);
        let mut quality = |name: &str| {
            let mut quality = Quality::new(name, name, "a");
            quality.next_probability = 0.1;
            cache.insert_quality(quality)
        };
        let (normal, uncommon) = (quality("normal"), quality("uncommon"));
        cache[normal].next = Some(uncommon);
        cache[uncommon].next = Some(normal);
        cache.update_quality_max_chain_length();
        assert!((1..=2).contains(&cache.quality_max_chain_length()));
    }
}
