//! `PyanodonPresetIntegrityTests.cs` and `PyanodonPresetCoverageAuditTests.cs`.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use super::super::{
    build_crafting_category_machines, json, prep_preset, recipe_crafting_categories, recipe_has_crafting_machine,
};
use super::*;
use crate::model::is_recipe_filtered;

fn export() -> &'static Value {
    static EXPORT: OnceLock<Value> = OnceLock::new();
    EXPORT.get_or_init(|| prep_preset(&fixture(PYANODON)).unwrap())
}

struct ExportedRecipe {
    name: String,
    craftable: bool,
    hidden: bool,
}

fn exported_recipes() -> Vec<ExportedRecipe> {
    let data = export();
    let machines = build_crafting_category_machines(data);
    json::array(data, "recipes")
        .filter_map(|node| {
            let name = json::string(node, "name").filter(|n| !n.is_empty())?;
            let category = json::string(node, "category").filter(|c| !c.is_empty())?;
            Some(ExportedRecipe {
                craftable: recipe_has_crafting_machine(&recipe_crafting_categories(node, &category), &machines),
                hidden: json::boolean(node, "hidden") == Some(true),
                name,
            })
        })
        .collect()
}

fn exported_names(array: &str) -> impl Iterator<Item = String> + '_ {
    json::array(export(), array).filter_map(|n| json::string(n, "name"))
}

fn resource_names() -> Vec<String> {
    exported_names("resources")
        .chain(exported_names("water_resources"))
        .collect()
}

#[test]
fn craftable_exported_recipes_are_loaded_and_only_uncraftable_ones_omitted() {
    let cache = pyanodon();
    let (missing, omitted): (Vec<_>, Vec<_>) = exported_recipes()
        .into_iter()
        .filter(|r| !cache.recipes().contains_key(&r.name))
        .partition(|r| r.craftable);
    let missing: Vec<_> = missing.into_iter().map(|r| r.name).collect();
    assert!(missing.is_empty(), "{missing:?}");
    assert!(!omitted.is_empty());
    let unexpected: Vec<_> = omitted
        .into_iter()
        .map(|r| r.name)
        .filter(|n| !n.contains("combustion"))
        .take(15)
        .collect();
    assert!(unexpected.is_empty(), "{unexpected:?}");
}

#[test]
fn craftable_exported_recipes_have_assemblers() {
    let cache = pyanodon();
    let unlinked: Vec<_> = exported_recipes()
        .into_iter()
        .filter(|r| r.craftable)
        .filter(|r| {
            let id = cache.recipes().get(&r.name);
            id.is_some_and(|&id| cache[id].assemblers.is_empty())
        })
        .map(|r| r.name)
        .collect();
    assert!(unlinked.is_empty(), "{unlinked:?}");
}

#[test]
fn hidden_recipes_with_machines_are_cached_and_disabled() {
    let cache = pyanodon();
    let hidden: Vec<_> = exported_recipes()
        .into_iter()
        .filter(|r| r.hidden && r.craftable)
        .collect();
    assert!(hidden.len() > 1000, "{}", hidden.len());
    let wrong: Vec<_> = hidden
        .into_iter()
        .filter(|r| cache.recipes().get(&r.name).is_none_or(|&id| cache[id].enabled()))
        .map(|r| r.name)
        .collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn all_exported_items_fluids_and_technologies_are_cached() {
    let cache = pyanodon();
    let items: Vec<_> = exported_names("items")
        .chain(exported_names("fluids"))
        .filter(|n| !cache.items().contains_key(n))
        .collect();
    assert!(items.is_empty(), "{items:?}");
    let technologies: Vec<_> = exported_names("technologies")
        .filter(|n| !cache.technologies().contains_key(n))
        .collect();
    assert!(technologies.is_empty(), "{technologies:?}");
}

#[test]
fn machine_only_recipes_exclude_the_player_assembler() {
    let cache = pyanodon();
    let wrong: Vec<_> = json::array(export(), "recipes")
        .filter(|r| json::boolean(r, "hide_from_player_crafting") == Some(true))
        .filter_map(|r| json::string(r, "name"))
        .filter(|name| {
            let id = cache.recipes().get(name);
            id.is_some_and(|&id| cache[id].assemblers.contains(cache.player_assembler()))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn all_resources_have_extraction_recipes() {
    let cache = pyanodon();
    let missing: Vec<_> = resource_names()
        .into_iter()
        .filter(|n| !cache.recipes().contains_key(&format!("§§r:e:{n}")))
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

/// The C# audit only prints its report; here its figures are also pinned down where the load
/// rules fix them.
#[test]
fn audit_preset_against_cache() {
    let cache = pyanodon();
    assert!(!cache.recipes().is_empty());

    let recipes: Vec<_> = cache.recipes().values().map(|&id| &cache[id]).collect();
    let available = recipes.iter().filter(|r| r.available).count();
    let without_assembler = recipes.iter().filter(|r| r.assemblers.is_empty()).count();
    let barrels: Vec<_> = exported_names("recipes").filter(|n| is_recipe_filtered(n)).collect();
    let barrels_unavailable = barrels
        .iter()
        .filter(|n| cache.recipes().get(n).is_some_and(|&id| !cache[id].available))
        .count();
    let barrels_cached = barrels.iter().filter(|n| cache.recipes().contains_key(n)).count();
    assert_eq!(barrels_unavailable, barrels_cached);

    let unavailable_extraction = resource_names()
        .iter()
        .filter(|n| {
            let id = cache.recipes().get(&format!("§§r:e:{n}"));
            id.is_some_and(|&id| !cache[id].available)
        })
        .count();
    let items = cache.available_items().count();
    println!(
        "recipes: cache={} available={available} without_assembler={without_assembler}\n\
         barrel recipes: export={} unavailable={barrels_unavailable}\n\
         unavailable extraction recipes: {unavailable_extraction}\n\
         items: cache={} available={items}; science packs: {}",
        recipes.len(),
        barrels.len(),
        cache.items().len(),
        cache.science_packs().len(),
    );
    assert!(available > 0 && available < recipes.len());
    assert!(items > 0);

    // Post-processing leaves no dangling links to removed recipes and no empty groups.
    let listed: HashSet<_> = cache.recipes().values().copied().collect();
    let dangling = cache.items().values().any(|&item| {
        let item = &cache[item];
        let mut linked = item.production_recipes.iter().chain(item.consumption_recipes.iter());
        linked.any(|r| !listed.contains(&r))
    });
    assert!(!dangling);
    assert!(cache.groups().values().all(|&g| !cache[g].subgroups.is_empty()));
    let mut by_group: HashMap<bool, usize> = HashMap::new();
    for &group in cache.groups().values() {
        *by_group.entry(cache[group].available).or_default() += 1;
    }
    assert!(by_group[&true] > 0);
}
