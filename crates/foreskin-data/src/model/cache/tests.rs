//! Ports of the preset-independent `DataCacheTests.cs` cases; those that load Vanilla in C#
//! build the objects they need by hand.

use crate::model::test_support::smelting;
use crate::model::*;

fn names<V>(map: &NameMap<V>) -> Vec<&str> {
    map.keys().collect()
}

#[test]
fn process_imported_items_adds_missing_item_placeholder() {
    let mut cache = DataCache::new(false);
    let name = "nonexistent-test-item-xyzzy";
    cache.process_imported_items([name]);
    let id = cache.missing_items().get(name).copied().unwrap();
    assert!(cache[id].is_missing);
    assert!(!cache[id].is_fluid());
    assert_eq!(cache[id].subgroup, cache.missing_subgroup());
    assert!(cache[cache.missing_subgroup()].items.contains(&id));
    assert!(!cache.items().contains_key(name));
}

#[test]
fn process_imported_items_skips_existing_and_duplicate_names() {
    let mut s = smelting();
    s.cache.process_imported_items(["import-a", "import-a", "iron-ore"]);
    assert_eq!(s.cache.missing_items().len(), 1);
    s.cache.process_imported_items(["import-a"]);
    assert_eq!(s.cache.missing_items().len(), 1);
}

#[test]
fn process_imported_entities_and_modules_add_placeholders() {
    let mut cache = DataCache::new(false);
    cache.process_imported_assemblers(["test-missing-assembler-xyzzy"]);
    cache.process_imported_modules(["test-missing-module-xyzzy"]);
    cache.process_imported_beacons(["test-missing-beacon-xyzzy"]);

    let assembler = *cache.missing_assemblers().get("test-missing-assembler-xyzzy").unwrap();
    assert!(cache[assembler].is_missing);
    assert_eq!(cache[assembler].energy_source, EnergySource::Void);
    let module = *cache.missing_modules().get("test-missing-module-xyzzy").unwrap();
    assert!(cache[module].is_missing);
    assert!(!cache.is_module_available(module));
    let beacon = *cache.missing_beacons().get("test-missing-beacon-xyzzy").unwrap();
    assert_eq!(cache[beacon].kind, EntityKind::Beacon);
    assert!(cache[beacon].beacon().is_some());
}

#[test]
fn process_imported_qualities_maps_known_quality_and_creates_unknown_level() {
    let mut s = smelting();
    let map = s.cache.process_imported_qualities([("normal", 0)]);
    assert_eq!(map["normal"], s.normal);

    let map = s.cache.process_imported_qualities([("save-only-quality-tier-3", 3)]);
    let id = map["save-only-quality-tier-3"];
    assert!(s.cache[id].is_missing);
    assert_eq!(s.cache[id].level, 3);
    assert_eq!(s.cache.missing_qualities().len(), 1);

    // same level under another name reuses it; a taken name gets a suffix
    let map = s.cache.process_imported_qualities([("other", 3)]);
    assert_eq!(map["other"], id);
    let map = s.cache.process_imported_qualities([("normal", 7)]);
    assert_eq!(s.cache[map["normal"]].name(), "normal_");
    assert_eq!(s.cache[map["normal"]].friendly_name(), "normal");
}

#[test]
fn process_imported_qualities_prefers_the_default_chain() {
    let mut s = smelting();
    let mut stray = Quality::new("stray", "Stray", "z");
    stray.level = 1;
    s.cache.insert_quality(stray);
    let mut uncommon = Quality::new("uncommon", "Uncommon", "b");
    uncommon.level = 1;
    let uncommon = s.cache.insert_quality(uncommon);
    s.cache[s.normal].next = Some(uncommon);

    let map = s.cache.process_imported_qualities([("renamed", 1)]);
    assert_eq!(map["renamed"], uncommon);
}

#[test]
fn clear_keeps_foreman_helper_objects() {
    let mut cache = DataCache::new(true);
    let heat_recipe_id = cache[cache.helpers().heat_recipe].recipe_id;
    for _ in 0..2 {
        assert!(cache.recipes().contains_key("§§r:h:heat-generation"));
        assert!(cache.recipes().contains_key("§§r:h:burner-electicity"));
        assert!(cache.items().contains_key("§§i:heat"));
        assert!(cache.groups().contains_key("§§g:extra_group"));
        assert!(cache.technologies().contains_key("§§t:starting_tech"));
        assert_eq!(
            names(cache.subgroups()),
            [
                "§§sg:extraction_items",
                "§§sg:extraction_fluids",
                "§§sg:extraction_fluids_2"
            ]
        );
        assert!(cache.items().keys().all(|n| n.starts_with("§§")));
        assert_eq!(cache.default_quality(), cache.helpers().error_quality);
        assert_eq!(cache[cache.helpers().heat_recipe].recipe_id, heat_recipe_id);
        cache.clear();
    }
}

#[test]
fn helper_objects_are_set_up_like_foreman() {
    let cache = DataCache::new(false);
    let h = *cache.helpers();

    let heat = &cache[h.heat_item];
    assert_eq!(heat.fuel_value, 1_000_000.0);
    assert_eq!(heat.base.icon, Icon::Graphic(graphics::HEAT));
    assert_eq!(heat.base.average_color, Rgb::DARK_RED);
    assert!(heat.production_recipes.contains(h.heat_recipe));

    let recipe = &cache[h.heat_recipe];
    assert_eq!(recipe.time, 1.0);
    assert_eq!(recipe.product(h.heat_item).unwrap().amount, 1.0);
    assert_eq!(recipe.subgroup, h.energy_heat);
    assert_eq!(cache[h.energy_heat].recipes, [h.heat_recipe, h.burner_recipe]);
    assert_eq!(cache[h.extra_group].subgroups.len(), 6);

    let player = &cache[cache.player_assembler()];
    assert_eq!(player.friendly_name(), "Player");
    assert_eq!(player.energy_source, EnergySource::Void);
    assert!(!cache.is_entity_available(cache.player_assembler()));
    assert_eq!(cache[cache.rocket_assembler()].kind, EntityKind::Rocket);
    assert_eq!(cache[cache.starting_tech()].tier, 0);
    assert!(cache[h.missing_assembler].is_missing);
    assert_eq!(cache[cache.missing_subgroup()].name(), "§§MISSING-SG");
    assert_eq!(cache[h.error_quality].friendly_name(), "ERROR");
    // not listed by name until a preset load adds them
    assert!(cache.assemblers().is_empty());
    assert!(cache.qualities().is_empty());
}

#[test]
fn clear_removes_loaded_data_and_missing_sets() {
    let mut s = smelting();
    s.cache.preset_name = Some("test".into());
    s.cache.science_packs_mut().push(s.plate);
    s.cache
        .science_pack_prerequisites_mut()
        .insert(s.plate, IdSet::default());
    s.cache.included_mods_mut().insert("base", "2.0".into());
    s.cache.update_quality_max_chain_length();
    s.cache.process_imported_items(["gone"]);
    s.cache.process_imported_qualities([("legendary", 5)]);
    s.cache.process_imported_assemblers(["a"]);
    s.cache.process_imported_modules(["m"]);
    s.cache.process_imported_beacons(["b"]);
    let mut recipe = RecipeShort::new("r");
    recipe.ingredients.push(("gone".into(), 1.0));
    s.cache.process_imported_recipes(&[recipe]).unwrap();
    s.cache
        .process_imported_plant_processes(&[PlantShort::new("p")])
        .unwrap();

    s.cache.clear();

    let c = &s.cache;
    assert!(c.qualities().is_empty() && c.missing_qualities().is_empty());
    assert!(c.science_packs().is_empty() && c.science_pack_prerequisites().is_empty());
    assert!(c.missing_recipes().is_empty() && c.missing_plant_processes().is_empty());
    assert!(c.missing_items().is_empty() && c.missing_assemblers().is_empty());
    assert!(c.missing_modules().is_empty() && c.missing_beacons().is_empty());
    assert!(c.assemblers().is_empty() && c.plant_processes().is_empty());
    assert!(c.included_mods().is_empty());
    assert!(c[c.missing_subgroup()].items.is_empty());
    let missing_assembler = &c[c.helpers().missing_assembler];
    assert!(missing_assembler.assembler().unwrap().recipes.is_empty());
    assert_eq!(c.default_quality(), c.helpers().error_quality);
    // C# keeps these
    assert_eq!(c.preset_name.as_deref(), Some("test"));
    assert_eq!(c.quality_max_chain_length(), 1);
}

#[test]
fn process_imported_recipes_links_existing_recipe_by_name_and_io() {
    let mut s = smelting();
    let mut short = RecipeShort::from_recipe(&s.cache, s.recipe);
    short.recipe_id = 424242;
    short.ingredients[0].1 = 99.0; // amounts may differ
    let links = s.cache.process_imported_recipes(&[short]).unwrap();
    assert_eq!(links.len(), 1);
    assert_eq!(links[&424242], s.recipe);
    assert!(s.cache.missing_recipes().is_empty());
}

#[test]
fn process_imported_recipes_creates_missing_recipe_with_known_and_missing_items() {
    let mut s = smelting();
    s.cache.process_imported_items(["save-only-ingredient-xyzzy"]);

    let mut short = RecipeShort::new("save-only-recipe-xyzzy");
    short.recipe_id = 9001;
    short.is_missing = true;
    short.ingredients = vec![("save-only-ingredient-xyzzy".into(), 2.0), ("iron-ore".into(), 1.0)];
    short.products = vec![("iron-plate".into(), 1.0)];

    let links = s.cache.process_imported_recipes(std::slice::from_ref(&short)).unwrap();

    let id = links[&9001];
    let missing = &s.cache[id];
    assert!(missing.is_missing);
    assert_eq!(s.cache.missing_recipe(&short), Some(id));
    assert!(missing.ingredient(s.ore).is_some());
    let gone = *s.cache.missing_items().get("save-only-ingredient-xyzzy").unwrap();
    assert_eq!(missing.ingredient(gone).unwrap().amount, 2.0);
    assert_eq!(missing.product(s.plate).unwrap().productivity_amount, 0.0);
    assert_eq!(missing.assemblers.len(), 1);
    assert!(s.cache[missing.assemblers.as_slice()[0]].is_missing);
    assert!(!s.cache.recipes().contains_key("save-only-recipe-xyzzy"));
}

#[test]
fn process_imported_recipes_reuses_existing_missing_recipe_entry() {
    let mut s = smelting();
    let mut short = RecipeShort::new("save-only-recipe-dedupe");
    short.recipe_id = 77;
    short.ingredients = vec![("iron-ore".into(), 1.0)];
    short.products = vec![("iron-plate".into(), 1.0)];
    let first = s.cache.process_imported_recipes(std::slice::from_ref(&short)).unwrap();
    short.ingredients[0].1 = 3.0; // keyed by names only
    let second = s.cache.process_imported_recipes(&[short]).unwrap();
    assert_eq!(s.cache.missing_recipes().len(), 1);
    assert_eq!(first[&77], second[&77]);
}

#[test]
fn process_imported_recipes_rejects_items_never_imported() {
    let mut cache = DataCache::new(false);
    let mut short = RecipeShort::new("r");
    short.products = vec![("nowhere".into(), 1.0)];
    assert_eq!(
        cache.process_imported_recipes(&[short]),
        Err(ImportError::UnknownItem("nowhere".into()))
    );
    assert!(cache.missing_recipes().is_empty());
}

#[test]
fn process_imported_plant_processes_creates_missing_when_unknown() {
    let mut cache = DataCache::new(false);
    cache.process_imported_items(["iron-plate"]);
    let mut short = PlantShort::new("save-only-plant-xyzzy");
    short.plant_id = 55;
    short.is_missing = true;
    short.products = vec![("iron-plate".into(), 1.0)];

    let links = cache
        .process_imported_plant_processes(std::slice::from_ref(&short))
        .unwrap();

    assert_eq!(links.len(), 1);
    let id = links[&55];
    assert_eq!(cache.missing_plant_process(&short), Some(id));
    assert!(cache[id].is_missing);
    let plate = *cache.missing_items().get("iron-plate").unwrap();
    assert_eq!(cache[id].product_amount(plate), Some(1.0));
    assert!(short.equals_process(&cache, id));
    assert_eq!(PlantShort::from_process(&cache, id), short);
}

#[test]
fn available_iterators_filter_by_availability() {
    let mut s = smelting();
    let heat = s.cache.helpers().heat_item;
    s.cache[s.ore].available = false;
    s.cache[s.recipe].available = false;
    s.cache[s.normal].available = false;
    let items: Vec<_> = s.cache.available_items().collect();
    assert_eq!(items, [heat, s.plate]);
    assert!(!s.cache.available_recipes().any(|r| r == s.recipe));
    assert_eq!(s.cache.available_recipes().count(), 2);
    assert_eq!(s.cache.available_qualities().count(), 0);
    assert_eq!(s.cache.available_groups().count(), 2);
    assert_eq!(s.cache.available_subgroups().count(), 4);
    assert_eq!(s.cache.available_plant_processes().count(), 0);
}

#[test]
fn entity_and_module_availability_follow_items() {
    let mut s = smelting();
    assert!(!s.cache.is_entity_available(s.furnace));
    s.cache[s.furnace].associated_items.push(s.plate);
    assert!(s.cache.is_entity_available(s.furnace));
    s.cache[s.recipe].available = false;
    assert!(!s.cache.is_entity_available(s.furnace));
    s.cache[s.furnace].available_override = true;
    assert!(s.cache.is_entity_available(s.furnace));

    let item = s.cache.insert_item(Item::new("speed-module", "Speed", s.subgroup, "c"));
    let module = s.cache.insert_module(Module::new("speed-module", "Speed"));
    assert_eq!(s.cache.module_associated_item(module), Some(item));
    assert!(s.cache.is_module_available(module));
    s.cache[item].available = false;
    assert!(!s.cache.is_module_available(module));

    s.cache[module].recipes.insert(s.recipe);
    s.cache.update_module_availabilities(module);
    assert_eq!(s.cache[module].available_recipes.as_ref().unwrap().len(), 1);
    s.cache[s.recipe].set_enabled(false);
    s.cache.update_module_availabilities(module);
    let enabled = s.cache[module].available_recipes.as_ref().unwrap();
    assert!(enabled.is_empty());
}

#[test]
fn energy_consumption_defaults_and_beacon_multiplier() {
    let mut s = smelting();
    assert_eq!(s.cache.energy_consumption(s.furnace, s.normal), 1000.0);
    s.cache[s.furnace].energy_consumptions.insert(s.normal, 180_000.0);
    s.cache[s.normal].beacon_power_multiplier = 0.5;
    assert_eq!(s.cache.energy_consumption(s.furnace, s.normal), 180_000.0);

    let beacon = Entity::new_beacon("beacon", "Beacon", EnergySource::Electric);
    let beacon = s.cache.insert_entity(beacon);
    assert_eq!(s.cache.energy_consumption(beacon, s.normal), 500.0);
    s.cache[beacon].energy_consumptions.insert(s.normal, 480_000.0);
    assert_eq!(s.cache.energy_consumption(beacon, s.normal), 240_000.0);
}

#[test]
fn fuel_consumption_rate() {
    let mut s = smelting();
    let rate = |c: &DataCache, fuel, t| c.base_fuel_consumption_rate(s.furnace, fuel, s.normal, t);
    s.cache[s.furnace].energy_consumptions.insert(s.normal, 180_000.0);
    s.cache[s.furnace].consumption_effectivity = 0.5;
    s.cache[s.ore].fuel_value = 4_000_000.0;
    // not an accepted fuel yet
    assert_eq!(rate(&s.cache, Some(s.ore), f64::NAN), 0.01);
    s.cache[s.furnace].fuels.insert(s.ore);
    // 180000 / (4000000 * 0.5)
    assert_eq!(rate(&s.cache, Some(s.ore), f64::NAN), 0.09);
    assert_eq!(rate(&s.cache, None, f64::NAN), 0.01);

    let mut steam = Item::new_fluid("steam", "Steam", s.subgroup, "c");
    steam.fluid = Some(FluidData {
        default_temperature: 15.0,
        specific_heat_capacity: 200.0,
        ..FluidData::default()
    });
    let steam = s.cache.insert_item(steam);
    s.cache[s.furnace].fuels.insert(steam);
    s.cache[s.furnace].is_temperature_fluid_burner = true;
    // 180000 / ((165 - 15) * 200 * 0.5)
    assert_eq!(rate(&s.cache, Some(steam), 165.0), 12.0);
    assert_eq!(rate(&s.cache, Some(steam), 15.0), 0.01);
    assert_eq!(rate(&s.cache, Some(steam), f64::NAN), 0.01);
    assert_eq!(rate(&s.cache, Some(s.ore), 165.0), 0.01);

    s.cache[s.furnace].is_missing = true;
    assert_eq!(rate(&s.cache, Some(steam), 165.0), 0.01);
}

#[test]
fn fluid_temperatures_in_recipes() {
    let mut s = smelting();
    let mut steam = Item::new_fluid("steam", "Steam", s.subgroup, "c");
    steam.fluid.as_mut().unwrap().default_temperature = 15.0;
    let steam = s.cache.insert_item(steam);
    let boil = s.cache.insert_recipe(Recipe::new("boil", "Boil", s.subgroup, "b"));
    let turbine = s
        .cache
        .insert_recipe(Recipe::new("turbine", "Turbine", s.subgroup, "c"));

    s.cache.recipe_add_product(boil, steam, 1.0, 0.0, 165.0);
    s.cache.recipe_add_product(boil, steam, 2.0, 1.0, 500.0);
    let product = *s.cache[boil].product(steam).unwrap();
    assert_eq!((product.amount, product.productivity_amount), (3.0, 1.0));
    assert_eq!(product.temperature, 165.0);
    s.cache.recipe_add_product(turbine, steam, 1.0, 0.0, f64::NAN);
    assert_eq!(s.cache[turbine].product(steam).unwrap().temperature, 15.0);

    s.cache.recipe_add_ingredient(turbine, steam, 1.0, 100.0, f64::NAN);
    s.cache.recipe_add_ingredient(turbine, steam, 1.0, 0.0, 0.0);
    let ingredient = *s.cache[turbine].ingredient(steam).unwrap();
    assert_eq!(ingredient.amount, 2.0);
    assert_eq!(ingredient.temperature, FRange::new(100.0, f64::INFINITY));
    let solid = s.cache[s.recipe].ingredient(s.ore).unwrap();
    assert!(solid.temperature.min.is_nan());

    assert!(s.cache.test_ingredient_connection(turbine, boil, steam));
    assert!(!s.cache.test_ingredient_connection(turbine, turbine, steam));
    assert!(!s.cache.test_ingredient_connection(boil, turbine, steam));

    assert_eq!(s.cache.product_friendly_name(boil, steam), "Steam (165°c)");
    assert_eq!(s.cache.product_friendly_name(turbine, steam), "Steam");
    assert_eq!(s.cache.ingredient_friendly_name(turbine, steam), "Steam");
    s.cache[steam].fluid.as_mut().unwrap().is_temperature_dependent = true;
    assert_eq!(s.cache.ingredient_friendly_name(turbine, steam), "Steam (min 100°c)");

    s.cache[turbine].delete_ingredient(steam);
    s.cache[turbine].delete_product(steam);
    assert!(s.cache[turbine].ingredients.is_empty() && s.cache[turbine].products.is_empty());
}

#[test]
fn quality_chain_and_max_length() {
    let mut s = smelting();
    let mut add = |name: &str| s.cache.insert_quality(Quality::new(name, name, "b"));
    let (uncommon, rare) = (add("uncommon"), add("rare"));
    s.cache[s.normal].next = Some(uncommon);
    s.cache[s.normal].next_probability = 0.1;
    s.cache[uncommon].next = Some(rare);
    let chain: Vec<_> = s.cache.quality_chain(s.normal).collect();
    assert_eq!(chain, [s.normal, uncommon, rare]);

    // uncommon -> rare has probability 0, so the longest rolling chain is 2
    s.cache.update_quality_max_chain_length();
    assert_eq!(s.cache.quality_max_chain_length(), 2);
    s.cache[uncommon].next_probability = 0.1;
    s.cache.update_quality_max_chain_length();
    assert_eq!(s.cache.quality_max_chain_length(), 3);

    // cycles terminate
    s.cache[rare].next = Some(s.normal);
    s.cache[rare].next_probability = 0.1;
    assert_eq!(s.cache.quality_chain(uncommon).count(), 3);
    s.cache.update_quality_max_chain_length();
    assert_eq!(s.cache.quality_max_chain_length(), 3);
}

#[test]
fn subgroup_contents_sort_by_order_string() {
    let mut s = smelting();
    let first = s.cache.insert_item(Item::new("first", "First", s.subgroup, "0"));
    s.cache.sort_subgroup_contents(s.subgroup);
    assert_eq!(s.cache[s.subgroup].items, [first, s.ore, s.plate]);

    let extra = s.cache.helpers().extra_group;
    s.cache[extra].subgroups.reverse();
    s.cache.sort_group_subgroups(extra);
    assert_eq!(s.cache[extra].subgroups[0], s.cache.helpers().extraction_items);
}

#[test]
fn name_and_io_comparers_across_caches() {
    let a = smelting();
    let mut b = smelting();
    b.cache[b.recipe].ingredients[0].amount = 5.0;
    assert!(a.cache.recipes_match_names(a.recipe, &b.cache, b.recipe));
    b.cache[b.recipe].ingredients.clear();
    assert!(!a.cache.recipes_match_names(a.recipe, &b.cache, b.recipe));

    let mut c = smelting();
    let mut d = smelting();
    let p = c.cache.insert_plant_process(PlantProcess::new("tree"));
    let q = d.cache.insert_plant_process(PlantProcess::new("tree"));
    assert!(c.cache.plant_processes_match_names(p, &d.cache, q));
    c.cache[p].seed = Some(c.ore);
    d.cache[q].seed = Some(d.ore);
    assert!(!c.cache.plant_processes_match_names(p, &d.cache, q));
    assert!(c.cache.plant_processes_match_names(p, &c.cache, p));
}
