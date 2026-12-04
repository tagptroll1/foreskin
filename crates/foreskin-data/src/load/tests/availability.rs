//! `DataCacheTests.cs`, post-processing parts.

use super::*;
use crate::enabled::{EnabledSet, SciencePackSelection};

#[test]
fn vanilla_science_packs_are_populated_and_ordered() {
    let cache = vanilla();
    let packs: Vec<&str> = cache.science_packs().iter().map(|&p| cache[p].name()).collect();
    assert_eq!(packs.first(), Some(&"automation-science-pack"), "{packs:?}");
    assert!(packs.contains(&"space-science-pack"), "{packs:?}");
    // Every pack comes after the packs needed to get it.
    for (at, &pack) in cache.science_packs().iter().enumerate() {
        for required in cache.science_pack_prerequisites()[&pack].iter() {
            let before = &cache.science_packs()[..at];
            assert!(before.contains(&required), "{packs:?}");
        }
    }
    let automation = cache.technologies().get("automation").copied().unwrap();
    assert!(!cache[automation].science_packs.is_empty());
    assert!(cache[automation].tier > 0);
    let plate = recipe(cache, "electronic-circuit");
    assert!(cache[plate].available);
}

#[test]
fn vanilla_available_recipes_are_a_proper_subset() {
    let cache = vanilla();
    let available = cache.available_recipes().count();
    assert!(available > 0 && available < cache.recipes().len(), "{available}");
}

#[test]
fn vanilla_barrel_recipes_are_filtered_with_recipe_lists() {
    let cache = vanilla();
    let barrels: Vec<_> = cache
        .recipes()
        .iter()
        .filter(|(name, _)| *name != "empty-barrel" && name.ends_with("-barrel"))
        .collect();
    assert!(!barrels.is_empty());
    for (name, &id) in barrels {
        assert!(!cache[id].available && !cache[id].enabled(), "{name}");
    }
}

#[test]
fn vanilla_default_enabled_state() {
    let cache = vanilla();
    for (name, &id) in cache.recipes().iter() {
        let recipe = &cache[id];
        assert_eq!(recipe.enabled(), recipe.available && !recipe.hidden_in_game, "{name}");
    }
    for &id in cache.assemblers().values() {
        if id != cache.player_assembler() && id != cache.rocket_assembler() {
            assert_eq!(cache[id].enabled(), cache.is_entity_available(id));
        }
    }
    let player = cache.player_assembler();
    assert!(cache[player].enabled() && !cache.is_entity_available(player));
    let rocket = cache.rocket_assembler();
    let silo = assembler(cache, "rocket-silo");
    assert_eq!(cache[rocket].enabled(), cache[silo].enabled());
    assert!(cache.is_entity_available(rocket));
}

#[test]
fn vanilla_all_science_packs_enable_the_default_recipes() {
    let cache = vanilla();
    let mut selection = SciencePackSelection::default();
    let last = *cache.science_packs().last().unwrap();
    selection.toggle(cache, last);
    for &pack in cache.science_packs() {
        if !selection.is_selected(pack) {
            selection.toggle(cache, pack);
        }
    }
    let all = selection.enabled_set(cache);
    let none = EnabledSet::from_science_packs(cache, &Default::default());
    let circuit = crate::enabled::EnabledObject::Recipe(recipe(cache, "electronic-circuit"));
    assert!(all.contains(circuit));
    assert!(none.len() < all.len());
}

#[test]
fn clear_after_load_had_science_packs_to_remove() {
    let mut cache = load(&bundled(VANILLA), false, true);
    assert!(!cache.science_packs().is_empty() && !cache.science_pack_prerequisites().is_empty());
    cache.clear();
    assert!(cache.science_packs().is_empty() && cache.science_pack_prerequisites().is_empty());
}
