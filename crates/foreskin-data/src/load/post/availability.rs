//! Technology and recipe availability (`ProcessAvailableStatuses`, steps 0-3; the fixpoint
//! and the default enabled state follow).

use std::collections::HashSet;

use super::recipe_ids;
use crate::model::{DataCache, DataObject, RecipeId, TechnologyId, is_recipe_filtered, is_recycling_recipe_filtered};

pub(super) fn process_available_statuses(cache: &mut DataCache) {
    let mut unlockable = HashSet::new();
    let technologies: Vec<TechnologyId> = cache.technologies().values().copied().collect();
    for technology in technologies {
        is_unlockable(cache, technology, &mut unlockable);
    }

    for id in recipe_ids(cache) {
        let available = cache[id].unlock_technologies.iter().any(|t| cache[t].available);
        cache[id].available = available;
    }

    if cache.use_recipe_filter_lists() {
        for id in recipe_ids(cache) {
            if is_recipe_filtered(cache[id].name()) || is_filtered_recycling(cache, id) {
                cache[id].available = false;
            }
        }
    }

    // No unlocks, or nothing in and nothing out (`§§` recipes are Foreman's own).
    for id in recipe_ids(cache) {
        let recipe = &cache[id];
        let empty = recipe.products.is_empty() && recipe.ingredients.is_empty() && !recipe.name().starts_with("§§");
        if recipe.unlock_technologies.is_empty() || empty {
            cache[id].available = false;
        }
    }
}

/// A technology is available only if all of its prerequisites are, transitively. Factorio's
/// technology graph has no cycles.
fn is_unlockable(cache: &mut DataCache, id: TechnologyId, unlockable: &mut HashSet<TechnologyId>) -> bool {
    if !cache[id].available {
        return false;
    }
    if unlockable.contains(&id) || cache[id].prerequisites.is_empty() {
        return true;
    }
    let prerequisites = cache[id].prerequisites.as_slice().to_vec();
    let available = prerequisites.into_iter().all(|p| is_unlockable(cache, p, unlockable));
    cache[id].available = available;
    if available {
        unlockable.insert(id);
    }
    available
}

fn is_filtered_recycling(cache: &DataCache, id: RecipeId) -> bool {
    let recipe = &cache[id];
    let ([product], [ingredient]) = (recipe.products.as_slice(), recipe.ingredients.as_slice()) else {
        return false;
    };
    let product = &cache[product.item];
    cache.items().get(product.name()) == Some(&recipe.products[0].item)
        && is_recycling_recipe_filtered(product.name(), cache[ingredient.item].name())
}
