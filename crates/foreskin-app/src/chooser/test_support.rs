use foreskin_data::load::{LoadOptions, Preset, load_preset};
use foreskin_data::model::{DataCache, ItemId, RecipeId};

pub fn vanilla() -> DataCache {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/presets");
    let options = LoadOptions {
        load_icons: false,
        filter_recipes: true,
    };
    let preset = Preset::new("Factorio 2.0 Vanilla", dir);
    load_preset(&preset, options, |_, _| {}).unwrap()
}

pub fn item(data: &DataCache, name: &str) -> ItemId {
    data.items().get(name).copied().unwrap()
}

pub fn recipe(data: &DataCache, name: &str) -> RecipeId {
    data.recipes().get(name).copied().unwrap()
}
