//! Preset loading: `.pjson(.zst)` export + `.json` overrides + `.dat` icons into a
//! [`DataCache`] (`DataCache.LoadAllData`, `PresetProcessor.cs`, `DataCaching/Loading`).

mod baseline;
mod compare;
mod crafting;
mod data;
mod entities;
pub mod export_format;
pub mod json;
mod machines;
pub mod post;
mod preset;
mod recipes;
mod rockets;
mod session;
mod technology;

#[cfg(test)]
mod tests;

use std::path::PathBuf;

use crate::icons::load_icon_cache;
use crate::model::{DataCache, DataObject, ItemId, QualityId};

pub use baseline::baseline_display_name;
pub use compare::test_preset;
pub use crafting::{build_crafting_category_machines, recipe_crafting_categories, recipe_has_crafting_machine};
pub use preset::{Preset, prep_preset, read_preset_info};

use session::LoadSession;

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("preset file {}: {source}", path.display())]
    Io { path: PathBuf, source: std::io::Error },
    #[error("preset file {}: {source}", path.display())]
    Json { path: PathBuf, source: serde_json::Error },
    #[error("preset file {}: the root is not a JSON object", .0.display())]
    NotAnObject(PathBuf),
    /// The export contradicts itself (unknown reference, duplicate name); C# throws here.
    #[error("invalid preset: {0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, LoadError>;

#[derive(Debug, Clone, Copy)]
pub struct LoadOptions {
    /// Read the `.dat` icon cache.
    pub load_icons: bool,
    /// Apply the recipe white and black lists (barrelling recipes and the like).
    pub filter_recipes: bool,
}

/// Loads a preset into a new cache. `progress` gets a percentage and a status text.
pub fn load_preset(preset: &Preset, options: LoadOptions, progress: impl FnMut(i32, &str)) -> Result<DataCache> {
    let mut cache = DataCache::new(options.filter_recipes);
    cache.load_all_data(preset, options.load_icons, progress)?;
    Ok(cache)
}

impl DataCache {
    /// Replaces the loaded data with that of `preset`. On error the cache is partly loaded.
    pub fn load_all_data(
        &mut self,
        preset: &Preset,
        load_icons: bool,
        mut progress: impl FnMut(i32, &str),
    ) -> Result<()> {
        self.clear();
        self.preset_name = Some(preset.name.clone());
        let data = prep_preset(preset)?;
        self.version = json::int(&data, export_format::VERSION_PROPERTY_NAME).unwrap_or(0);

        if load_icons {
            let path = preset.icon_cache_path();
            match load_icon_cache(&path, 0, 90, &mut progress) {
                Ok(icons) => self.icons = icons,
                Err(error) => {
                    log::error!("Failed to load icon cache from {}: {error}", path.display());
                    let file = format!("{}.dat", preset.name);
                    self.icon_cache_error = Some(format!(
                        "The icon cache \"{file}\" could not be read.\n\nRe-import the preset to rebuild the cache."
                    ));
                }
            }
        }

        progress(90, "Processing Data...");
        Loader::new(self).load(&data)?;
        post::run_after_preset_parsed(self);

        progress(98, "Finalizing...");
        progress(100, "Done!");
        Ok(())
    }
}

fn invalid(message: impl Into<String>) -> LoadError {
    LoadError::Invalid(message.into())
}

/// Builds the objects of one preset document into a cleared cache.
struct Loader<'a> {
    cache: &'a mut DataCache,
    session: LoadSession,
}

impl<'a> Loader<'a> {
    fn new(cache: &'a mut DataCache) -> Self {
        Self {
            cache,
            session: LoadSession::new(),
        }
    }

    /// The C# `LoadAllData` order, up to post-processing.
    fn load(&mut self, data: &serde_json::Value) -> Result<()> {
        self.load_data(data)?;
        self.load_entities(data)?;
        self.link_recipes_to_crafting_category_machines();
        self.load_rocket_launches(data)?;
        let character = json::array(data, "entities").find(|e| json::string(e, "name").as_deref() == Some("character"));
        self.load_character(character);

        let rocket = self.cache.rocket_assembler();
        let name = self.cache[rocket].name().to_string();
        self.cache.assemblers_mut().insert(name, rocket);

        self.finalize_recipe_crafting_links();
        Ok(())
    }

    fn item(&self, name: &str) -> Result<ItemId> {
        let found = self.cache.items().get(name).copied();
        found.ok_or_else(|| invalid(format!("unknown item \"{name}\"")))
    }

    /// Default temperature of an item that has to be a fluid.
    fn default_temperature(&self, item: ItemId) -> Result<f64> {
        match &self.cache[item].fluid {
            Some(fluid) => Ok(fluid.default_temperature),
            None => Err(invalid(format!("item \"{}\" is not a fluid", self.cache[item].name()))),
        }
    }

    fn quality(&self, name: &str) -> Result<QualityId> {
        let found = self.cache.qualities().get(name).copied();
        found.ok_or_else(|| invalid(format!("unknown quality \"{name}\"")))
    }

    fn quality_ids(&self) -> Vec<QualityId> {
        self.cache.qualities().values().copied().collect()
    }
}

/// Fails on a name the export lists twice.
fn ensure_new<V>(map: &crate::model::NameMap<V>, name: &str) -> Result<()> {
    if map.contains_key(name) {
        Err(invalid(format!("duplicate name \"{name}\"")))
    } else {
        Ok(())
    }
}
