//! Finishes a parsed preset (`DataCachePostLoadProcessor.cs`): pruning, availability, default
//! enabled state, science packs, group cleanup and fluid temperature dependencies.

mod availability;
mod fixpoint;
mod net_sort;
mod science;

pub use fixpoint::{FixpointOutcome, run_item_availability_fixpoint, should_remain_available};

use crate::enabled::apply_default_enabled;
use crate::model::{DataCache, DataObject, FRange, GroupId, ItemId, RecipeId, SubgroupId};

/// Runs once all preset objects exist and are linked.
pub fn run_after_preset_parsed(cache: &mut DataCache) {
    sort_groups_and_subgroups(cache);
    remove_recipes_without_assemblers(cache);
    availability::process_available_statuses(cache);
    run_item_availability_fixpoint(cache);
    apply_default_enabled(cache);
    science::process_science_packs(cache);
    cleanup_groups(cache);
    update_fluid_temperature_dependencies(cache);
}

fn group_ids(cache: &DataCache) -> Vec<GroupId> {
    cache.groups().values().copied().collect()
}

fn subgroup_ids(cache: &DataCache) -> Vec<SubgroupId> {
    cache.subgroups().values().copied().collect()
}

fn recipe_ids(cache: &DataCache) -> Vec<RecipeId> {
    cache.recipes().values().copied().collect()
}

fn item_ids(cache: &DataCache) -> Vec<ItemId> {
    cache.items().values().copied().collect()
}

fn sort_groups_and_subgroups(cache: &mut DataCache) {
    for group in group_ids(cache) {
        cache.sort_group_subgroups(group);
    }
    for subgroup in subgroup_ids(cache) {
        cache.sort_subgroup_contents(subgroup);
    }
}

/// Drops recipes no exported machine can ever craft. Hidden recipes with machines stay, so the
/// user can enable them.
fn remove_recipes_without_assemblers(cache: &mut DataCache) {
    for id in recipe_ids(cache) {
        let recipe = &cache[id];
        if !recipe.assemblers.is_empty() || recipe.has_crafting_machine_in_preset {
            continue;
        }
        let name = recipe.name().to_string();
        let ingredients: Vec<ItemId> = recipe.ingredients.iter().map(|i| i.item).collect();
        let products: Vec<ItemId> = recipe.products.iter().map(|p| p.item).collect();
        let technologies = recipe.unlock_technologies.as_slice().to_vec();
        let modules = recipe.assembler_modules.as_slice().to_vec();
        let subgroup = recipe.subgroup;

        for item in ingredients {
            cache[item].consumption_recipes.remove(id);
        }
        for item in products {
            cache[item].production_recipes.remove(id);
        }
        for technology in technologies {
            cache[technology].unlocked_recipes.remove(id);
        }
        for module in modules {
            cache[module].recipes.remove(id);
        }
        cache[subgroup].recipes.retain(|&r| r != id);
        cache.recipes_mut().remove(&name);
        log::info!("Removal of Recipe: {name} due to having no assemblers associated with it.");
    }
}

/// Deletes empty subgroups and groups, marks those with nothing available, and re-sorts.
fn cleanup_groups(cache: &mut DataCache) {
    for id in subgroup_ids(cache) {
        let subgroup = &cache[id];
        let Some(group) = subgroup.group else {
            continue;
        };
        if subgroup.items.is_empty() && subgroup.recipes.is_empty() {
            let name = subgroup.name().to_string();
            cache[group].subgroups.retain(|&s| s != id);
            cache.subgroups_mut().remove(&name);
        }
    }
    for id in group_ids(cache) {
        if cache[id].subgroups.is_empty() {
            let name = cache[id].name().to_string();
            cache.groups_mut().remove(&name);
        }
    }

    for id in subgroup_ids(cache) {
        let subgroup = &cache[id];
        let any_item = subgroup.items.iter().any(|&i| cache[i].available);
        if !any_item && !subgroup.recipes.iter().any(|&r| cache[r].available) {
            cache[id].available = false;
        }
    }
    for id in group_ids(cache) {
        if !cache[id].subgroups.iter().any(|&s| cache[s].available) {
            cache[id].available = false;
        }
    }

    sort_groups_and_subgroups(cache);
}

/// A fluid is temperature dependent when some produced temperature can fall outside the range
/// every consumer accepts.
fn update_fluid_temperature_dependencies(cache: &mut DataCache) {
    for id in item_ids(cache) {
        let item = &cache[id];
        if !item.is_fluid() {
            continue;
        }
        let mut production = FRange::new(f64::MAX, f64::MIN);
        // The largest minimum and the smallest maximum over all consumers.
        let mut consumption = FRange::new(f64::MIN, f64::MAX);
        for recipe in item.production_recipes.iter() {
            if let Some(product) = cache[recipe].product(id) {
                production.min = production.min.min(product.temperature);
                production.max = production.max.max(product.temperature);
            }
        }
        for recipe in item.consumption_recipes.iter() {
            if let Some(ingredient) = cache[recipe].ingredient(id) {
                consumption.min = consumption.min.max(ingredient.temperature.min);
                consumption.max = consumption.max.min(ingredient.temperature.max);
            }
        }
        let dependent = !consumption.contains_range(production);
        if let Some(fluid) = &mut cache[id].fluid {
            fluid.is_temperature_dependent = dependent;
        }
    }
}
