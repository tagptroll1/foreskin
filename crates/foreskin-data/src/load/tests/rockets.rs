//! Rocket launch recipes per rocket silo (Space Exploration's space probe silo).

use serde_json::json;

use super::super::{Loader, post, prep_preset};
use super::*;
use crate::enabled::{SavedEnabled, restore_saved_enabled};
use crate::model::EntityKind;

const PROBE_SILO: &str = "se-space-probe-rocket-silo";
const DEPLOY: &str = "se-space-probe-rocket-deploy";
const PROBE_ASSEMBLER: &str = "§§a:rocket-assembler:se-space-probe-rocket-silo";
const PROBE_LAUNCH: &str = "§§r:rl:launch-satellite:se-space-probe-rocket-silo";

/// The SE fixture as a newer export would write it: the silo fields set.
fn injected_data() -> Value {
    let mut data = prep_preset(&fixture(SE_KRASTORIO)).unwrap();
    let entities = data["entities"].as_array_mut().unwrap();
    for entity in entities {
        let name = entity["name"].as_str().map(str::to_owned);
        match name.as_deref() {
            Some("rocket-silo") => {
                entity["rocket_parts_required"] = json!(100);
                entity["fixed_recipe"] = json!("rocket-part");
            }
            Some(PROBE_SILO) => {
                entity["rocket_parts_required"] = json!(1);
                entity["fixed_recipe"] = json!(DEPLOY);
            }
            _ => {}
        }
    }
    // The real export has no technology unlocking the deploy recipe (SE runs it as the silo's
    // fixed recipe); make sure the fixture reproduces that.
    for technology in data["technologies"].as_array_mut().unwrap() {
        if let Some(recipes) = technology["recipes"].as_array_mut() {
            recipes.retain(|name| name.as_str() != Some(DEPLOY));
        }
    }
    data
}

fn technology_names(cache: &DataCache, id: RecipeId) -> Vec<String> {
    let mut names: Vec<_> = cache[id]
        .unlock_technologies
        .iter()
        .map(|technology| cache[technology].name().to_string())
        .collect();
    names.sort();
    names
}

#[test]
fn the_probe_silo_recipes_unlock_with_the_silo() {
    let mut cache = parse(&injected_data());
    let placing: Vec<RecipeId> = cache[assembler(&cache, PROBE_SILO)]
        .associated_items
        .iter()
        .flat_map(|&item| cache[item].production_recipes.iter())
        .collect();
    assert!(!placing.is_empty());
    let mut expected: Vec<String> = placing.iter().flat_map(|&r| technology_names(&cache, r)).collect();
    expected.sort();
    expected.dedup();
    assert!(expected.contains(&"se-space-probe".to_string()));
    assert_eq!(technology_names(&cache, recipe(&cache, DEPLOY)), expected);
    assert_eq!(technology_names(&cache, recipe(&cache, PROBE_LAUNCH)), expected);

    // Recipes with unlocks of their own keep them.
    assert_eq!(technology_names(&cache, recipe(&cache, "rocket-part")), ["rocket-silo"]);
    assert_eq!(
        technology_names(&cache, recipe(&cache, "§§r:rl:launch-satellite")),
        ["rocket-silo"]
    );

    post::run_after_preset_parsed(&mut cache);
    crate::enabled::apply_default_enabled(&mut cache);
    for name in [DEPLOY, PROBE_LAUNCH] {
        let id = recipe(&cache, name);
        assert!(cache[id].available, "{name} available");
        assert!(cache[id].enabled(), "{name} enabled");
    }
    for name in [PROBE_SILO, PROBE_ASSEMBLER] {
        let id = assembler(&cache, name);
        assert!(cache.is_entity_available(id), "{name} available");
        assert!(cache[id].enabled(), "{name} enabled");
    }
}

fn parse(data: &Value) -> DataCache {
    let mut cache = DataCache::new(true);
    Loader::new(&mut cache).load(data).unwrap();
    cache
}

#[test]
fn the_probe_silo_gets_its_own_launch_recipe() {
    let cache = parse(&injected_data());
    let launch = recipe(&cache, PROBE_LAUNCH);
    assert!(ingredient_amount(&cache, launch, "satellite") > 0.0);
    assert_eq!(ingredient_amount(&cache, launch, "se-space-probe-rocket-deployed"), 1.0);
    let base = recipe(&cache, "§§r:rl:launch-satellite");
    assert_eq!(
        product_amount(&cache, launch, "se-satellite-telemetry"),
        product_amount(&cache, base, "se-satellite-telemetry")
    );
    assert_eq!(product_amount(&cache, launch, "se-satellite-telemetry"), 200.0);
    assert_eq!(
        cache[launch].friendly_name(),
        "Rocket Launch: Navigation satellite (Space probe rocket silo)"
    );
    assert_eq!(assembler_names(&cache, launch), [PROBE_ASSEMBLER]);
    // The graph's rocket speed rule keys on this kind.
    assert_eq!(cache[assembler(&cache, PROBE_ASSEMBLER)].kind, EntityKind::Rocket);

    // The base recipe and its assembler stay as saves know them.
    assert_eq!(cache[base].friendly_name(), "Rocket Launch: Navigation satellite");
    assert_eq!(ingredient_amount(&cache, base, "rocket-part"), 100.0);
    assert_eq!(assembler_names(&cache, base), ["§§a:rocket-assembler"]);

    // The hidden launch pad dummy cannot be built, so it gets nothing.
    // (the silo's own crafting recipe has that name, so only launch recipes are checked)
    assert!(
        cache
            .recipes()
            .keys()
            .all(|name| !(name.starts_with("§§r:rl:") && name.contains("se-rocket-launch-pad-silo")))
    );
    assert!(
        !cache
            .assemblers()
            .contains_key("§§a:rocket-assembler:se-rocket-launch-pad-silo")
    );
}

#[test]
fn an_export_without_silo_fields_adds_no_probe_recipes() {
    let cache = parse(&prep_preset(&fixture(SE_KRASTORIO)).unwrap());
    assert!(
        cache
            .recipes()
            .keys()
            .all(|name| !(name.starts_with("§§r:rl:") && name.contains(PROBE_SILO)))
    );
    assert!(!cache.recipes().contains_key(PROBE_LAUNCH));
    assert!(!cache.assemblers().contains_key(PROBE_ASSEMBLER));
    let base = recipe(&cache, "§§r:rl:launch-satellite");
    assert_eq!(ingredient_amount(&cache, base, "rocket-part"), 100.0);
}

#[test]
fn a_silo_assembler_follows_its_silo_enabled_state() {
    let mut cache = parse(&injected_data());
    post::run_after_preset_parsed(&mut cache);
    let probe = assembler(&cache, PROBE_ASSEMBLER);
    crate::enabled::apply_default_enabled(&mut cache);
    assert!(cache[probe].enabled());
    assert!(cache[probe].available_override);

    let with_silo = [PROBE_SILO.to_string()];
    let empty: [String; 0] = [];
    restore_saved_enabled(
        &mut cache,
        SavedEnabled {
            beacons: &empty,
            assemblers: &with_silo,
            modules: &empty,
            recipes: &empty,
        },
    );
    assert!(cache[probe].enabled());
    restore_saved_enabled(
        &mut cache,
        SavedEnabled {
            beacons: &empty,
            assemblers: &empty,
            modules: &empty,
            recipes: &empty,
        },
    );
    assert!(!cache[probe].enabled());
}
