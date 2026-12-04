//! Technology tiers, science packs and their prerequisites (`ProcessSciencePacks`).

use std::collections::{HashMap, HashSet};

use super::{net_sort, recipe_ids};
use crate::model::{DataCache, IdSet, ItemId, RecipeId, TechnologyId};

pub(super) fn process_science_packs(cache: &mut DataCache) {
    let technologies: Vec<TechnologyId> = cache.technologies().values().copied().collect();

    // Step 1: a technology needs every pack its prerequisites need (listed at 0 cost), and its
    // tier is its longest distance from the starting technology.
    let mut requirements = Requirements::default();
    let mut tiered = HashSet::from([cache.starting_tech()]);
    for &id in &technologies {
        requirements.of(cache, id);
        tier(cache, id, &mut tiered);
        for pack in requirements.by_technology[&id].as_slice().to_vec() {
            cache[id].add_science_pack(pack, 0.0);
        }
    }
    let packs = std::mem::take(&mut requirements.packs);

    // Step 2: the packs necessary to acquire each pack.
    let mut started = HashSet::new();
    for pack in packs.iter() {
        update_pack_prerequisites(cache, pack, &mut started);
    }
    for &id in &technologies {
        for pack in packs_of(cache, id) {
            for required in prerequisites_of(cache, pack) {
                cache[id].add_science_pack(required, 0.0);
            }
        }
    }

    // Step 3: a pack's tier is that of the first technology unlocking it; packs no recipe
    // unlocks (space science) take that of the first technology needing them.
    let mut tiers = HashMap::new();
    for pack in packs.iter() {
        let unlockers = cache[pack].production_recipes.iter();
        let unlocking = unlockers.flat_map(|r| cache[r].unlock_technologies.iter());
        let lowest = unlocking.map(|t| cache[t].tier).min().or_else(|| {
            let needing = requirements.by_technology.iter().filter(|(_, set)| set.contains(pack));
            needing.map(|(&t, _)| cache[t].tier).min()
        });
        tiers.insert(pack, lowest.unwrap_or(0));
        cache.science_packs_mut().push(pack);
    }

    // Step 4: packs come after their prerequisites, otherwise by tier.
    let mut sorted = cache.science_packs().to_vec();
    sort_packs(cache, &tiers, &mut sorted);
    *cache.science_packs_mut() = sorted;
    for &id in &technologies {
        let mut order = packs_of(cache, id);
        sort_packs(cache, &tiers, &mut order);
        let amounts: HashMap<ItemId, f64> = cache[id].science_packs.iter().copied().collect();
        cache[id].science_packs = order.into_iter().map(|p| (p, amounts[&p])).collect();
    }

    // Step 5: the distinct minimal pack sets that unlock each recipe.
    for id in recipe_ids(cache) {
        let sets = minimal_pack_sets(cache, id);
        cache[id].unlock_science_packs = sets;
    }
}

#[derive(Default)]
struct Requirements {
    by_technology: HashMap<TechnologyId, IdSet<ItemId>>,
    /// Every required pack, in order of discovery.
    packs: IdSet<ItemId>,
}

impl Requirements {
    /// Fills in `technology` and its prerequisites. Some research lists one pack but sits
    /// behind research needing many.
    fn of(&mut self, cache: &DataCache, technology: TechnologyId) {
        if self.by_technology.contains_key(&technology) {
            return;
        }
        let mut required: IdSet<ItemId> = cache[technology].science_packs.iter().map(|&(p, _)| p).collect();
        for prerequisite in cache[technology].prerequisites.iter() {
            self.of(cache, prerequisite);
            for pack in self.by_technology[&prerequisite].iter() {
                required.insert(pack);
            }
        }
        for pack in required.iter() {
            self.packs.insert(pack);
        }
        self.by_technology.insert(technology, required);
    }
}

fn tier(cache: &mut DataCache, id: TechnologyId, tiered: &mut HashSet<TechnologyId>) -> i32 {
    if !tiered.contains(&id) {
        let mut highest = 0;
        for prerequisite in cache[id].prerequisites.as_slice().to_vec() {
            highest = highest.max(tier(cache, prerequisite, tiered));
        }
        cache[id].tier = highest + 1;
        tiered.insert(id);
    }
    cache[id].tier
}

fn packs_of(cache: &DataCache, technology: TechnologyId) -> Vec<ItemId> {
    cache[technology].science_packs.iter().map(|&(p, _)| p).collect()
}

fn prerequisites_of(cache: &DataCache, pack: ItemId) -> Vec<ItemId> {
    let found = cache.science_pack_prerequisites().get(&pack);
    found.map(|set| set.as_slice().to_vec()).unwrap_or_default()
}

/// Only the packs common to every way of unlocking the pack count. `started` also stops the
/// recursion on a pack that needs itself (C# overflows the stack).
fn update_pack_prerequisites(cache: &mut DataCache, pack: ItemId, started: &mut HashSet<ItemId>) {
    if !started.insert(pack) {
        return;
    }
    let recipes = &cache[pack].production_recipes;
    // First available recipe and technology, else the first one.
    let recipe = recipes
        .iter()
        .find(|&r| cache[r].available)
        .or_else(|| recipes.iter().next());
    let technology = recipe.and_then(|r| {
        let unlocks = &cache[r].unlock_technologies;
        unlocks
            .iter()
            .find(|&t| cache[t].available)
            .or_else(|| unlocks.iter().next())
    });
    let mut common = technology.map(|t| packs_of(cache, t)).unwrap_or_default();
    for recipe in recipes.iter() {
        for technology in cache[recipe].unlock_technologies.iter() {
            common.retain(|&p| cache[technology].science_pack_amount(p).is_some());
        }
    }

    let mut prerequisites: IdSet<ItemId> = common.iter().copied().collect();
    for required in common {
        update_pack_prerequisites(cache, required, started);
        for inherited in prerequisites_of(cache, required) {
            prerequisites.insert(inherited);
        }
    }
    cache.science_pack_prerequisites_mut().insert(pack, prerequisites);
}

fn sort_packs(cache: &DataCache, tiers: &HashMap<ItemId, i32>, packs: &mut [ItemId]) {
    let prerequisites = cache.science_pack_prerequisites();
    let needs = |a: ItemId, b: ItemId| prerequisites.get(&a).is_some_and(|set| set.contains(b));
    net_sort::sort_by(packs, |a, b| {
        let by_tier = tiers[&a].cmp(&tiers[&b]) as i32;
        by_tier
            + if needs(a, b) {
                1000
            } else if needs(b, a) {
                -1000
            } else {
                0
            }
    });
}

fn minimal_pack_sets(cache: &DataCache, recipe: RecipeId) -> Vec<Vec<ItemId>> {
    let subset = |a: &[ItemId], b: &[ItemId]| a.iter().all(|p| b.contains(p));
    let mut sets: Vec<Vec<ItemId>> = Vec::new();
    for technology in cache[recipe].unlock_technologies.iter() {
        let packs = packs_of(cache, technology);
        let mut covered = false;
        sets.retain(|existing| {
            if subset(existing, &packs) {
                covered = true;
                true
            } else {
                !subset(&packs, existing)
            }
        });
        if !covered {
            sets.push(packs);
        }
    }
    sets
}
