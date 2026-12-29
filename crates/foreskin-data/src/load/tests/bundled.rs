//! The bundled and fixture presets load with the objects the C# loader rules yield.

use std::collections::HashSet;

use super::super::rockets::silo_plans;
use super::super::{Loader, json, prep_preset};
use super::*;
use crate::model::fluid_limits;

fn has_strings(node: &Value, keys: &[&str]) -> bool {
    keys.iter().all(|key| json::string(node, key).is_some())
}

fn has_numbers(node: &Value, keys: &[&str]) -> bool {
    keys.iter().all(|key| json::double(node, key).is_some())
}

#[derive(Debug, PartialEq)]
struct Counts {
    items: usize,
    recipes: usize,
    technologies: usize,
    modules: usize,
    qualities: usize,
    assemblers: usize,
    beacons: usize,
    plant_processes: usize,
    groups: usize,
    subgroups: usize,
}

/// The object counts the C# loader rules give for a preset document, worked out from the JSON.
fn expected_counts(data: &Value) -> Counts {
    let subgroups: HashSet<String> = json::array(data, "subgroups")
        .filter(|n| has_strings(n, &["name", "order"]))
        .filter_map(|n| json::string(n, "name"))
        .collect();
    let subgroup_ok = |n: &Value| json::string(n, "subgroup").is_none_or(|s| subgroups.contains(&s));

    // Heat, then fluids, then the items not already listed as fluids.
    let mut items = HashSet::from(["§§i:heat".to_string()]);
    let fluids = json::array(data, "fluids").filter(|n| {
        has_strings(n, &["name", "localised_name", "order", "icon_name"])
            && has_numbers(
                n,
                &[
                    "default_temperature",
                    "heat_capacity",
                    "gas_temperature",
                    "max_temperature",
                ],
            )
            && subgroup_ok(n)
    });
    items.extend(fluids.filter_map(|n| json::string(n, "name")));
    let solids = json::array(data, "items").filter(|n| {
        has_strings(n, &["name", "localised_name", "order"])
            && has_numbers(n, &["stack_size", "weight", "ingredient_to_weight_coefficient"])
            && subgroup_ok(n)
    });
    items.extend(solids.filter_map(|n| json::string(n, "name")));

    // Heat generation and the burner generator, then every source of recipes.
    let mut recipes: HashSet<String> = ["§§r:h:heat-generation", "§§r:h:burner-electicity"]
        .map(str::to_string)
        .into();
    let crafted = json::array(data, "recipes")
        .filter(|n| has_strings(n, &["name", "localised_name", "order", "category"]) && subgroup_ok(n));
    recipes.extend(crafted.filter_map(|n| json::string(n, "name")));
    let extracted = json::array(data, "resources")
        .chain(json::array(data, "water_resources"))
        .filter(|n| has_strings(n, &["name", "localised_name"]))
        .filter(|n| {
            json::array(n, "products").any(|p| {
                json::string(p, "name").is_some_and(|name| items.contains(&name))
                    && json::double(p, "amount").is_none_or(|a| a > 0.0)
            })
        });
    recipes.extend(
        extracted
            .filter_map(|n| json::string(n, "name"))
            .map(|n| format!("§§r:e:{n}")),
    );

    let entities: Vec<&Value> = json::array(data, "entities")
        .filter(|n| has_strings(n, &["name", "localised_name"]))
        .collect();
    // Player (if the export has a character) and rocket.
    let mut assemblers = 1 + usize::from(find_named(data, "entities", "character").is_some());
    let mut beacons = 0;
    for entity in &entities {
        let text = |key| json::string(entity, key);
        match text("type").as_deref() {
            Some("beacon") => beacons += 1,
            Some(
                "mining-drill" | "furnace" | "assembling-machine" | "rocket-silo" | "reactor" | "burner-generator",
            ) => {
                assemblers += 1;
            }
            Some("offshore-pump") => match json::strings(entity, "out_pipe_filters").next() {
                None => assemblers += 1,
                Some(filter) => {
                    let name = format!("§§r:e:{filter}");
                    if recipes.contains(&name) || items.contains(&filter) {
                        recipes.insert(name);
                        assemblers += 1;
                    }
                }
            },
            Some("boiler") => {
                if let (Some(input), Some(output)) = (text("fluid_ingredient"), text("fluid_product")) {
                    let temperature = json::double(entity, "target_temperature").unwrap_or(0.0);
                    recipes.insert(format!("§§r:b:{input}:{output}:{temperature}"));
                    assemblers += 1;
                }
            }
            Some("generator") => {
                if let Some(input) = text("fluid_ingredient") {
                    let fluid = find_named(data, "fluids", &input).unwrap();
                    let default = json::double(fluid, "default_temperature").unwrap();
                    let mut min = json::double(entity, "minimum_temperature").unwrap_or(f64::NAN);
                    let mut max = json::double(entity, "maximum_temperature").unwrap_or(f64::NAN);
                    if min < default {
                        min = default;
                    }
                    if max > fluid_limits::MAX_TEMP {
                        max = f64::NAN;
                    }
                    recipes.insert(format!("§§r:g:{input}:{min}>{max}"));
                    assemblers += 1;
                }
            }
            _ => {}
        }
    }

    // One launch recipe per launchable item and silo; silos beyond `rocket-silo` add an assembler.
    let silos = silo_plans(data);
    assemblers += silos.iter().filter(|silo| !silo.is_base()).count();
    let launched: Vec<String> = json::array(data, "items")
        .chain(json::array(data, "fluids"))
        .filter(|n| json::get(n, "rocket_launch_products").is_some())
        .filter_map(|n| json::string(n, "name"))
        .collect();
    for silo in &silos {
        recipes.extend(launched.iter().map(|n| silo.recipe_name(n)));
    }

    let count = |array: &str, keys: &[&str]| json::array(data, array).filter(|n| has_strings(n, keys)).count();
    let exported_qualities = json::array(data, "qualities").count();
    let has_normal = find_named(data, "qualities", "normal").is_some();
    Counts {
        items: items.len(),
        recipes: recipes.len(),
        technologies: 1 + count("technologies", &["name", "localised_name"]),
        modules: json::array(data, "modules")
            .filter(|n| has_strings(n, &["name", "localised_name", "category"]) && has_numbers(n, &["tier"]))
            .count(),
        qualities: exported_qualities + if has_normal { 0 } else { 2 },
        assemblers,
        beacons,
        plant_processes: json::array(data, "items")
            .filter(|n| json::get(n, "plant_results").is_some() && has_numbers(n, &["plant_growth_time"]))
            .count(),
        groups: 1 + count("groups", &["name", "localised_name", "order", "icon_name"]),
        // Only the extraction subgroups of Foreman's own are listed by name.
        subgroups: 3 + subgroups.len(),
    }
}

fn counts(cache: &DataCache) -> Counts {
    Counts {
        items: cache.items().len(),
        recipes: cache.recipes().len(),
        technologies: cache.technologies().len(),
        modules: cache.modules().len(),
        qualities: cache.qualities().len(),
        assemblers: cache.assemblers().len(),
        beacons: cache.beacons().len(),
        plant_processes: cache.plant_processes().len(),
        groups: cache.groups().len(),
        subgroups: cache.subgroups().len(),
    }
}

#[test]
fn bundled_presets_load_with_the_expected_object_counts() {
    for (name, cache) in [(VANILLA, vanilla()), (SPACE_AGE, space_age())] {
        let data = prep_preset(&bundled(name)).unwrap();
        // Counted before post-processing, which prunes recipes and groups.
        let mut parsed = DataCache::new(true);
        Loader::new(&mut parsed).load(&data).unwrap();
        assert_eq!(counts(&parsed), expected_counts(&data), "{name}");
        assert_eq!(cache.version, 1, "{name}");
    }
    let cache = vanilla();
    assert_eq!(cache.assemblers().len(), 22);
    assert_eq!(cache.beacons().len(), 1);
    assert_eq!(cache.qualities().len(), 2);
}

#[test]
fn compressed_fixture_presets_load() {
    for (name, cache) in [(PYANODON, pyanodon()), (SE_KRASTORIO, se_krastorio())] {
        assert_eq!(cache.preset_name.as_deref(), Some(name));
        assert!(cache.items().len() > 500, "{name}: {}", cache.items().len());
        assert!(cache.recipes().len() > 500, "{name}: {}", cache.recipes().len());
        assert!(cache.items().contains_key("iron-plate"), "{name}");
    }
}

#[test]
fn space_age_has_quality_tiers_and_plants() {
    let cache = space_age();
    let normal = cache.default_quality();
    assert_eq!(cache[normal].name(), "normal");
    assert!(cache[normal].next.is_some());
    assert!(cache.quality_max_chain_length() > 1);
    assert!(!cache.plant_processes().is_empty());
}

#[test]
fn vanilla_assembling_machine_2_values() {
    let cache = vanilla();
    let normal = cache.default_quality();
    let id = assembler(cache, "assembling-machine-2");
    let machine = &cache[id];
    assert_eq!(machine.friendly_name(), "Assembling machine 2");
    assert_eq!(machine.speed(normal), 0.75);
    assert_eq!(machine.module_slots, 2);
    assert_eq!(machine.energy_drain, 5000.0);
    assert_eq!(machine.consumption_effectivity, 1.0);
    assert_eq!(cache.energy_consumption(id, normal), 150_000.0);
    let data = machine.assembler().unwrap();
    assert!(data.allow_modules && data.allow_beacons);
    assert!(data.recipes.contains(recipe(cache, "electronic-circuit")));
}

#[test]
fn vanilla_electronic_circuit_values() {
    let cache = vanilla();
    let id = recipe(cache, "electronic-circuit");
    assert_eq!(cache[id].time, 0.5);
    assert_eq!(cache[id].max_productivity_bonus, 3.0);
    assert_eq!(cache[id].ingredients.len(), 2);
    assert_eq!(ingredient_amount(cache, id, "iron-plate"), 1.0);
    assert_eq!(ingredient_amount(cache, id, "copper-cable"), 3.0);
    assert_eq!(product_amount(cache, id, "electronic-circuit"), 1.0);
    assert!(assembler_names(cache, id).contains(&"§§a:player-assembler"));
    assert!(cache[id].has_crafting_machine_in_preset);
}

#[test]
fn vanilla_extraction_recipes_take_beacon_modules() {
    let cache = vanilla();
    let speed = cache.modules().get("speed-module").copied().unwrap();
    for name in ["§§r:e:crude-oil", "§§r:e:iron-ore"] {
        assert!(cache[recipe(cache, name)].beacon_modules.contains(speed), "{name}");
    }
}

#[test]
fn vanilla_generated_recipes() {
    let cache = vanilla();
    let normal = cache.default_quality();

    let boiling = recipe(cache, "§§r:b:water:steam:165");
    assert_eq!(cache[boiling].friendly_name(), "Water boiling to 165°c Steam");
    assert_eq!(ingredient_amount(cache, boiling, "water"), 60.0);
    assert_eq!(product_amount(cache, boiling, "steam"), 600.0);
    assert_eq!(cache[boiling].product(item(cache, "steam")).unwrap().temperature, 165.0);
    assert!((cache[assembler(cache, "boiler")].speed(normal) - 0.1).abs() < 1e-9);

    let generating = recipe(cache, "§§r:g:steam:100>NaN");
    let steam = cache[generating].ingredient(item(cache, "steam")).unwrap();
    assert_eq!((steam.temperature.min, steam.temperature.max), (100.0, f64::INFINITY));
    assert_eq!(cache[assembler(cache, "steam-engine")].speed(normal), 0.5);
    assert_eq!(cache[assembler(cache, "steam-turbine")].operation_temperature, 500.0);

    let water = recipe(cache, "§§r:e:water");
    assert_eq!(product_amount(cache, water, "water"), 60.0);
    assert_eq!(assembler_names(cache, water), ["offshore-pump"]);

    let reactor = assembler(cache, "nuclear-reactor");
    assert!(cache[cache.helpers().heat_recipe].assemblers.contains(reactor));
    assert!(
        cache[assembler(cache, "heat-exchanger")]
            .fuels
            .contains(cache.helpers().heat_item)
    );
}
