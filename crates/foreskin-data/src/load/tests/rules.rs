//! `BaselineQualitiesTests.cs`, `PresetCraftingCompatibilityTests.cs`,
//! `PresetMissingSubgroupTests.cs`, `PresetExportFormatTests.cs`, and special cases no
//! shipped preset shows.

use std::fs;

use serde_json::json;

use super::super::export_format::{self, CURRENT_VERSION};
use super::super::{Loader, baseline_display_name, prep_preset, recipe_crafting_categories};
use super::*;
use crate::model::Item;

#[test]
fn baseline_tiers_have_fixed_labels() {
    assert_eq!(baseline_display_name("normal"), Some("Normal"));
    assert_eq!(baseline_display_name("quality-unknown"), Some("Unknown"));
    assert_eq!(baseline_display_name("legendary"), None);
}

#[test]
fn crafting_categories_merge_exported_arrays() {
    let recipe = json!({
        "category": "chemistry",
        "crafting_categories": ["chemistry", "advanced-chemistry"],
        "additional_categories": ["smelting"]
    });
    assert_eq!(
        recipe_crafting_categories(&recipe, "chemistry"),
        ["chemistry", "advanced-chemistry", "smelting"]
    );
    let recipe = json!({"category": "crafting", "additional_categories": ["advanced-crafting"]});
    assert_eq!(
        recipe_crafting_categories(&recipe, "crafting"),
        ["crafting", "advanced-crafting"]
    );
}

#[test]
fn item_without_subgroup_uses_the_missing_subgroup() {
    let mut cache = DataCache::new(false);
    let node = json!({
        "name": "item-cam",
        "localised_name": "Item Cam",
        "order": "z[item-cam]",
        "stack_size": 1,
        "weight": 1,
        "ingredient_to_weight_coefficient": 1
    });
    Loader::new(&mut cache).process_item(&node).unwrap();
    let id = item(&cache, "item-cam");
    assert_eq!(cache[id].subgroup, cache.missing_subgroup());
}

#[test]
fn recipe_without_subgroup_uses_the_missing_subgroup() {
    let mut cache = DataCache::new(false);
    let subgroup = cache.missing_subgroup();
    cache.insert_item(Item::new("dummy-product", "dummy-product", subgroup, "z"));
    let node = json!({
        "name": "test-recipe-no-sg",
        "localised_name": "Test",
        "order": "a",
        "category": "crafting",
        "energy": 1,
        "products": [{"name": "dummy-product", "type": "item", "amount": 1, "p_amount": 1}],
        "ingredients": []
    });
    Loader::new(&mut cache).process_recipe(&node).unwrap();
    let id = recipe(&cache, "test-recipe-no-sg");
    assert_eq!(cache[id].subgroup, subgroup);
}

#[test]
fn export_without_version_is_outdated() {
    let cache = DataCache::new(false);
    assert_eq!(export_format::read_version(Some(&cache)), 0);
    assert!(export_format::is_outdated(Some(&cache)));
    assert!(export_format::is_outdated(None));
    let (_, text) = export_format::outdated_warning(Some(&cache)).unwrap();
    assert!(text.contains("older version of Foreskin") && text.contains("Settings menu"));
}

#[test]
fn current_version_is_not_outdated() {
    let mut cache = DataCache::new(false);
    cache.version = 1;
    assert_eq!(export_format::read_version(Some(&cache)), CURRENT_VERSION);
    assert!(!export_format::is_outdated(Some(&cache)));
    assert!(export_format::outdated_warning(Some(&cache)).is_none());
}

#[test]
fn compressed_export_with_overrides_baseline_qualities_and_filtered_pump() {
    let dir = std::env::temp_dir().join(format!("foreskin-load-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let export = json!({
        "fluids": [{
            "name": "water", "localised_name": "Water", "order": "a", "icon_name": "icon.i.water",
            "default_temperature": 15, "heat_capacity": 2000, "gas_temperature": 100,
            "max_temperature": 100
        }],
        "entities": [{
            "name": "pump", "localised_name": "Pump", "type": "offshore-pump",
            "out_pipe_filters": ["water"]
        }]
    });
    let overrides = json!({"fluids": [{"name": "water", "localised_name": "Wet"}]});
    let compressed = zstd::stream::encode_all(export.to_string().as_bytes(), 0).unwrap();
    fs::write(dir.join("tiny 1.0.pjson.zst"), compressed).unwrap();
    // With a byte order mark, as Windows editors write it.
    fs::write(dir.join("tiny 1.0.json"), format!("\u{feff}{overrides}")).unwrap();

    let preset = Preset::new("tiny 1.0", &dir);
    let cache = load(&preset, true, true);
    let mut parsed = DataCache::new(true);
    Loader::new(&mut parsed).load(&prep_preset(&preset).unwrap()).unwrap();
    fs::remove_dir_all(&dir).unwrap();

    assert_eq!(cache.version, 0);
    assert!(cache.icons.is_empty() && cache.icon_cache_error.is_none());
    let normal = &cache[cache.default_quality()];
    assert_eq!(normal.friendly_name(), "Normal");
    assert!(normal.available && normal.enabled());
    let unknown = cache.qualities().get("quality-unknown").copied().unwrap();
    assert!(!cache[unknown].available && cache[unknown].enabled());
    assert_eq!(cache.quality_max_chain_length(), 1);

    // The pump creates the recipe for its filter but, as in C#, is not linked to it, so
    // post-processing drops it.
    let extraction = recipe(&parsed, "§§r:e:water");
    assert_eq!(parsed[extraction].friendly_name(), "Wet Extraction");
    assert_eq!(product_amount(&parsed, extraction, "water"), 60.0);
    assert!(parsed[extraction].assemblers.is_empty());
    assert!(!cache.recipes().contains_key("§§r:e:water"));
    assert!(cache.assemblers().contains_key("pump"));
    // No character in the export: the player assembler stays unlisted.
    assert!(!cache.assemblers().contains_key("§§a:player-assembler"));
    assert!(cache.assemblers().contains_key("§§a:rocket-assembler"));
}
