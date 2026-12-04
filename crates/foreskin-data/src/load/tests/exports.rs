//! `FluidMiningExportTests.cs`, `PyanodonBoilerExportTests.cs`,
//! `SEKrastorioSatelliteTelemetryTests.cs` (load part).

use super::super::{json, prep_preset};
use super::*;

const WATER_STEAM_250: &str = "§§r:b:water:steam:250";

/// `(resource, fluid)` of every resource that needs a fluid to be mined.
fn fluid_mining(data: &Value) -> Vec<(String, String)> {
    json::array(data, "resources")
        .filter(|r| json::double(r, "fluid_amount").is_some_and(|a| a > 0.0))
        .filter_map(|r| Some((json::string(r, "name")?, json::string(r, "required_fluid")?)))
        .collect()
}

#[test]
fn vanilla_uranium_ore_exports_required_fluid_as_string() {
    let data = prep_preset(&bundled(VANILLA)).unwrap();
    let uranium = find_named(&data, "resources", "uranium-ore").unwrap();
    assert!(json::get(uranium, "required_fluid").is_some_and(Value::is_string));
    assert_eq!(
        json::string(uranium, "required_fluid").as_deref(),
        Some("sulfuric-acid")
    );
    assert!(json::double(uranium, "fluid_amount").unwrap() > 0.0);
}

#[test]
fn vanilla_uranium_extraction_has_fluid_unlocks_and_miners() {
    let cache = vanilla();
    let id = recipe(cache, "§§r:e:uranium-ore");
    assert_eq!(ingredient_amount(cache, id, "sulfuric-acid"), 1.0);
    assert_eq!(product_amount(cache, id, "uranium-ore"), 1.0);
    assert_eq!(cache[id].time, 2.0);
    assert_eq!(cache[id].friendly_name(), "Uranium ore Extraction");
    assert_eq!(cache[id].subgroup, cache.helpers().extraction_items);
    assert!(!cache[id].unlock_technologies.is_empty());
    assert!(assembler_names(cache, id).contains(&"electric-mining-drill"));
}

#[test]
fn pyanodon_has_fluid_mining_resources_with_string_fluid_names() {
    let data = prep_preset(&fixture(PYANODON)).unwrap();
    assert!(!fluid_mining(&data).is_empty());
    let not_strings: Vec<_> = json::array(&data, "resources")
        .filter(|r| json::get(r, "required_fluid").is_some_and(|f| !f.is_string()))
        .filter_map(|r| json::string(r, "name"))
        .collect();
    assert!(not_strings.is_empty(), "{not_strings:?}");
}

#[test]
fn pyanodon_fluid_mining_extractions_have_fluid_unlocks_and_miners() {
    let data = prep_preset(&fixture(PYANODON)).unwrap();
    let cache = pyanodon();
    let mut failures = Vec::new();
    for (resource, fluid) in fluid_mining(&data) {
        let Some(&id) = cache.recipes().get(&format!("§§r:e:{resource}")) else {
            failures.push(format!("{resource}: no extraction recipe"));
            continue;
        };
        if !cache[id].ingredients.iter().any(|i| cache[i.item].name() == fluid) {
            failures.push(format!("{resource}: missing fluid ingredient {fluid}"));
        }
        if cache[id].unlock_technologies.is_empty() {
            failures.push(format!("{resource}: no unlock technology"));
        }
        if cache[id].assemblers.is_empty() {
            failures.push(format!("{resource}: no miner"));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn pyanodon_oil_boiler_exports_water_to_steam() {
    let data = prep_preset(&fixture(PYANODON)).unwrap();
    let boiler = find_named(&data, "entities", "oil-boiler-mk01").unwrap();
    assert_eq!(json::string(boiler, "fluid_ingredient").as_deref(), Some("water"));
    assert_eq!(json::string(boiler, "fluid_product").as_deref(), Some("steam"));
    assert_eq!(json::double(boiler, "target_temperature"), Some(250.0));
}

#[test]
fn pyanodon_boilers_share_the_water_to_steam_250_recipe() {
    let cache = pyanodon();
    let id = recipe(cache, WATER_STEAM_250);
    assert!(cache.assemblers().contains_key("oil-boiler-mk01"));
    let names = assembler_names(cache, id);
    assert!(names.contains(&"oil-boiler-mk01"), "{names:?}");
    assert!(names.contains(&"boiler"), "{names:?}");
}

#[test]
fn se_krastorio_satellite_launch_produces_telemetry() {
    let cache = se_krastorio();
    let launch = recipe(cache, "§§r:rl:launch-satellite");
    assert!(ingredient_amount(cache, launch, "satellite") > 0.0);
    assert_eq!(product_amount(cache, launch, "se-satellite-telemetry"), 200.0);
    assert_eq!(ingredient_amount(cache, launch, "rocket-part"), 100.0);
}
