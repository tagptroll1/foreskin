//! Ports of the load parts of the C# preset tests. Availability and everything else set by
//! post-processing is not asserted here.

mod bundled;
mod data_cache;
mod exports;
mod rules;

use std::path::PathBuf;
use std::sync::OnceLock;

use serde_json::Value;

use super::{LoadOptions, Preset, load_preset};
use crate::model::{DataCache, DataObject, EntityId, ItemId, RecipeId};

const VANILLA: &str = "Factorio 2.0 Vanilla";
const SPACE_AGE: &str = "Factorio 2.0 Space Age";
const PYANODON: &str = "Factorio 2.0 Pyanodon";
const SE_KRASTORIO: &str = "Factorio 2.0 SEKrastorio";

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn bundled(name: &str) -> Preset {
    Preset::new(name, repository().join("assets/presets"))
}

fn fixture(name: &str) -> Preset {
    Preset::new(name, repository().join("tests/fixtures"))
}

fn load(preset: &Preset, load_icons: bool, filter_recipes: bool) -> DataCache {
    let options = LoadOptions {
        load_icons,
        filter_recipes,
    };
    load_preset(preset, options, |_, _| {}).unwrap_or_else(|error| panic!("{}: {error}", preset.name))
}

macro_rules! shared_cache {
    ($name:ident, $preset:expr) => {
        fn $name() -> &'static DataCache {
            static CACHE: OnceLock<DataCache> = OnceLock::new();
            CACHE.get_or_init(|| load(&$preset, false, true))
        }
    };
}

shared_cache!(vanilla, bundled(VANILLA));
shared_cache!(space_age, bundled(SPACE_AGE));
shared_cache!(pyanodon, fixture(PYANODON));
shared_cache!(se_krastorio, fixture(SE_KRASTORIO));

fn item(cache: &DataCache, name: &str) -> ItemId {
    *cache.items().get(name).unwrap_or_else(|| panic!("no item {name}"))
}

fn recipe(cache: &DataCache, name: &str) -> RecipeId {
    *cache.recipes().get(name).unwrap_or_else(|| panic!("no recipe {name}"))
}

fn assembler(cache: &DataCache, name: &str) -> EntityId {
    *cache
        .assemblers()
        .get(name)
        .unwrap_or_else(|| panic!("no assembler {name}"))
}

fn assembler_names(cache: &DataCache, id: RecipeId) -> Vec<&str> {
    cache[id].assemblers.iter().map(|a| cache[a].name()).collect()
}

fn ingredient_amount(cache: &DataCache, id: RecipeId, name: &str) -> f64 {
    let found = cache[id].ingredient(item(cache, name));
    found.unwrap_or_else(|| panic!("no ingredient {name}")).amount
}

fn product_amount(cache: &DataCache, id: RecipeId, name: &str) -> f64 {
    let found = cache[id].product(item(cache, name));
    found.unwrap_or_else(|| panic!("no product {name}")).amount
}

fn find_named<'a>(data: &'a Value, array: &str, name: &str) -> Option<&'a Value> {
    super::json::array(data, array).find(|n| super::json::string(n, "name").as_deref() == Some(name))
}
