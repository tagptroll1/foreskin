//! `DataCacheTests.cs`, load parts.

use super::super::{prep_preset, read_preset_info, test_preset};
use super::*;
use crate::icons::{is_foic_file, read_foic};
use crate::model::{Icon, RecipeShort};

fn names(data: &Value, array: &str) -> Vec<String> {
    super::super::json::array(data, array)
        .filter_map(|n| super::super::json::string(n, "name"))
        .collect()
}

fn non_helper_items(cache: &DataCache) -> usize {
    cache.items().keys().filter(|n| !n.starts_with("§§")).count()
}

fn short(name: &str, id: i64, missing: bool, ingredients: &[(&str, f64)], products: &[(&str, f64)]) -> RecipeShort {
    let owned = |list: &[(&str, f64)]| list.iter().map(|&(n, a)| (n.to_string(), a)).collect();
    RecipeShort {
        name: name.to_string(),
        recipe_id: id,
        is_missing: missing,
        ingredients: owned(ingredients),
        products: owned(products),
    }
}

#[test]
fn vanilla_preset_files_exist() {
    let preset = bundled(VANILLA);
    assert!(preset.export_path().is_file());
    assert!(preset.icon_cache_path().is_file());
}

#[test]
fn icon_caches_of_bundled_presets_are_valid_foic() {
    for name in [VANILLA, SPACE_AGE] {
        let path = bundled(name).icon_cache_path();
        assert!(is_foic_file(&path).unwrap(), "{name}");
        let icons = read_foic(&path, |_, _| {}).unwrap();
        assert!(icons.len() > 100, "{name}: {}", icons.len());
        assert!(!icons["icon.i.iron-plate"].png.is_empty(), "{name}");
    }
}

#[test]
fn load_with_icons_assigns_them_and_reports_progress() {
    let mut steps = Vec::new();
    let options = LoadOptions {
        load_icons: true,
        filter_recipes: true,
    };
    let cache = load_preset(&bundled(VANILLA), options, |percent, text| {
        steps.push((percent, text.to_string()))
    })
    .unwrap();
    assert!(cache.icon_cache_error.is_none());
    let plate = item(&cache, "iron-plate");
    assert_eq!(cache[plate].base.icon, Icon::Cached("icon.i.iron-plate".to_string()));
    let [_, r, g, b] = cache.icons["icon.i.iron-plate"].color;
    let color = cache[plate].base.average_color;
    assert_eq!((color.r, color.g, color.b), (r, g, b));
    let boiling = recipe(&cache, "§§r:b:water:steam:165");
    assert!(matches!(
        cache[boiling].base.icon,
        Icon::Combined {
            diagonal_slice: true,
            ..
        }
    ));

    assert_eq!(steps.first(), Some(&(0, "Loading Icons...".to_string())));
    let tail: Vec<(i32, &str)> = steps
        .iter()
        .rev()
        .take(3)
        .rev()
        .map(|(p, t)| (*p, t.as_str()))
        .collect();
    assert_eq!(
        tail,
        [(90, "Processing Data..."), (98, "Finalizing..."), (100, "Done!")]
    );
}

#[test]
fn read_preset_info_vanilla_includes_base_mod() {
    let info = read_preset_info(&bundled(VANILLA));
    assert!(info.mod_list.is_some_and(|mods| mods.contains_key("base")));
    assert!(!info.expensive_recipes && !info.expensive_technology);
    assert!(read_preset_info(&bundled("no such preset")).mod_list.is_none());
}

#[test]
fn prep_preset_vanilla_contains_iron_plate_and_all_mods() {
    let preset = bundled(VANILLA);
    let data = prep_preset(&preset).unwrap();
    assert!(find_named(&data, "items", "iron-plate").is_some());
    let mods = read_preset_info(&preset).mod_list.unwrap();
    assert_eq!(super::super::json::array(&data, "mods").count(), mods.len());
}

#[test]
fn test_preset_vanilla_returns_comparable_error_package() {
    let preset = bundled(VANILLA);
    let data = prep_preset(&preset).unwrap();
    let mods = read_preset_info(&preset).mod_list.unwrap();
    let items: Vec<String> = names(&data, "items").into_iter().take(50).collect();
    let qualities = names(&data, "qualities");
    let recipes: Vec<RecipeShort> = names(&data, "recipes")
        .into_iter()
        .take(50)
        .map(RecipeShort::new)
        .collect();
    let errors = test_preset(&preset, &mods, &items, &qualities, &recipes, &[]).unwrap();
    assert_eq!(errors.preset.name, VANILLA);
    assert!(errors.missing_items.is_empty() && errors.missing_mods.is_empty());
    assert!(errors.missing_qualities.is_empty() && errors.missing_recipes.is_empty());
}

#[test]
fn test_preset_vanilla_knows_recipes_and_matches_the_boiler_amounts() {
    let preset = bundled(VANILLA);
    let mods = read_preset_info(&preset).mod_list.unwrap();
    let cache = vanilla();
    let boiler = RecipeShort::from_recipe(cache, recipe(cache, "§§r:b:water:steam:165"));
    assert_eq!(boiler.products, [("steam".to_string(), 600.0)]);
    let recipes = [RecipeShort::new("iron-plate"), boiler];
    let errors = test_preset(&preset, &mods, &[], &[], &recipes, &[]).unwrap();
    assert!(!errors.missing_recipes.contains(&"iron-plate".to_string()));
    assert!(!errors.incorrect_recipes.contains(&"§§r:b:water:steam:165".to_string()));
}

#[test]
fn imported_qualities_map_by_level_or_become_missing() {
    let mut cache = load(&bundled(VANILLA), false, true);
    let map = cache.process_imported_qualities([("normal", 0)]);
    assert_eq!(cache[map["normal"]].level, 0);
    let map = cache.process_imported_qualities([("save-only-quality-tier-3", 3)]);
    let missing = map["save-only-quality-tier-3"];
    assert!(cache[missing].is_missing);
    assert_eq!(cache[missing].level, 3);
    assert!(cache.missing_qualities().values().any(|&q| q == missing));
}

#[test]
fn clear_after_load_removes_everything_and_reload_restores_it() {
    let preset = bundled(VANILLA);
    let mut cache = load(&preset, false, true);
    assert_eq!(cache.preset_name.as_deref(), Some(VANILLA));
    assert!(cache.qualities().contains_key("normal"));

    cache.clear();
    assert!(cache.qualities().is_empty() && cache.missing_qualities().is_empty());
    assert!(cache.science_packs().is_empty() && cache.science_pack_prerequisites().is_empty());
    assert!(cache.missing_recipes().is_empty() && cache.missing_plant_processes().is_empty());
    assert_eq!(non_helper_items(&cache), 0);

    cache.load_all_data(&preset, false, |_, _| {}).unwrap();
    assert!(cache.items().contains_key("iron-plate"));
    assert_eq!(cache.items().len(), vanilla().items().len());
}

#[test]
fn vanilla_core_items_recipes_and_helpers() {
    let cache = vanilla();
    assert!(cache.items().contains_key("copper-plate"));
    assert!(cache.technologies().contains_key("automation"));
    assert!(cache[item(cache, "steam")].is_fluid() && cache[item(cache, "water")].is_fluid());

    let plate = recipe(cache, "iron-plate");
    assert!(cache[plate].ingredient(item(cache, "iron-ore")).is_some());
    assert!(cache[plate].product(item(cache, "iron-plate")).is_some());
    assert!(cache[plate].assemblers.contains(assembler(cache, "stone-furnace")));

    assert!(cache.items().len() > 100 && cache.recipes().len() > 100);
    assert!(cache.assemblers().len() > 15 && cache.technologies().len() > 25);
    let automation = cache.technologies().get("automation").copied().unwrap();
    assert!(!cache[automation].science_packs.is_empty());
}

#[test]
fn vanilla_reactor_and_turbine_energy_values() {
    let cache = vanilla();
    let quality = cache.default_quality();
    let reactor = assembler(cache, "nuclear-reactor");
    let turbine = assembler(cache, "steam-turbine");
    assert_eq!(cache.energy_consumption(reactor, quality), 40_000_000.0);
    assert!((cache[reactor].speed(quality) - 40.0).abs() < 1e-6);
    assert_eq!(cache[turbine].energy_production(quality), 5_820_000.0);
    assert_eq!(cache.energy_consumption(turbine, quality), 0.0);
}

#[test]
fn vanilla_default_quality_is_normal() {
    let cache = vanilla();
    let quality = &cache[cache.default_quality()];
    assert_eq!(quality.name(), "normal");
    assert_eq!(quality.friendly_name(), "Normal");
    assert!(quality.available && quality.enabled());
}

#[test]
fn vanilla_player_and_rocket_assemblers_are_registered() {
    let cache = vanilla();
    assert_eq!(assembler(cache, "§§a:player-assembler"), cache.player_assembler());
    assert_eq!(assembler(cache, "§§a:rocket-assembler"), cache.rocket_assembler());
}

#[test]
fn vanilla_satellite_rocket_launch() {
    let cache = vanilla();
    let launch = recipe(cache, "§§r:rl:launch-satellite");
    assert!(cache[launch].assemblers.contains(cache.rocket_assembler()));
    assert_eq!(cache[launch].friendly_name(), "Rocket Launch: Satellite");
    assert_eq!(cache[launch].time, 1.0);
    assert_eq!(ingredient_amount(cache, launch, "satellite"), 1.0);
    assert_eq!(ingredient_amount(cache, launch, "rocket-part"), 100.0);
    assert_eq!(product_amount(cache, launch, "space-science-pack"), 1000.0);
}

#[test]
fn vanilla_productivity_module_is_linked_to_crafting_recipes() {
    let cache = vanilla();
    let module = cache.modules().get("productivity-module-3").copied().unwrap();
    assert!(cache[module].recipes.contains(recipe(cache, "electronic-circuit")));
}

#[test]
fn imported_recipe_links_to_the_loaded_one() {
    let mut cache = load(&bundled(VANILLA), false, true);
    let plate = recipe(&cache, "iron-plate");
    let saved = short(
        "iron-plate",
        424_242,
        false,
        &[("iron-ore", 1.0)],
        &[("iron-plate", 1.0)],
    );
    let links = cache.process_imported_recipes(&[saved]).unwrap();
    assert_eq!(links.len(), 1);
    assert_eq!(links[&424_242], plate);
    assert!(cache.missing_recipes().is_empty());
}

#[test]
fn imported_unknown_recipe_becomes_missing_once() {
    let mut cache = load(&bundled(VANILLA), false, true);
    cache.process_imported_items(["save-only-ingredient-xyzzy"]);
    let saved = short(
        "save-only-recipe-xyzzy",
        9001,
        true,
        &[("save-only-ingredient-xyzzy", 2.0), ("iron-ore", 1.0)],
        &[("iron-plate", 1.0)],
    );
    let first = cache.process_imported_recipes(std::slice::from_ref(&saved)).unwrap();
    let second = cache.process_imported_recipes(std::slice::from_ref(&saved)).unwrap();
    let id = first[&9001];
    assert_eq!(second[&9001], id);
    assert_eq!(cache.missing_recipes().len(), 1);
    assert!(cache[id].is_missing);
    assert!(cache[id].ingredient(item(&cache, "iron-ore")).is_some());
    let unknown = cache
        .missing_items()
        .get("save-only-ingredient-xyzzy")
        .copied()
        .unwrap();
    assert!(cache[id].ingredient(unknown).is_some());
    let assemblers: Vec<_> = cache[id].assemblers.iter().collect();
    assert_eq!(assemblers.len(), 1);
    assert!(cache[assemblers[0]].is_missing);
}

#[test]
fn barrel_recipes_stay_available_without_recipe_lists() {
    let cache = load(&bundled(VANILLA), false, false);
    assert!(cache[recipe(&cache, "crude-oil-barrel")].available);
}
