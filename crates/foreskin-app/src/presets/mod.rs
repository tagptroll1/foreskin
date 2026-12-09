//! Windows on top of the preset import: importing a preset, choosing one for a graph that was
//! saved with another, and enabling objects from a Factorio save file (`PresetImportForm`,
//! `PresetSelectionForm`, `SavefileLoadForm`).

pub mod compare;
pub mod import;
pub mod savefile;
pub mod select;

use std::path::{Path, PathBuf};

use foreskin_data::import::SystemPaths;
use foreskin_data::load::Preset;

use crate::paths::{AppPaths, list_presets};

/// Where the windows find Factorio, the bundled mods and the user's presets.
#[derive(Debug, Clone)]
pub struct PresetEnv {
    pub system: SystemPaths,
    pub assets: PathBuf,
    pub presets_dir: PathBuf,
    /// Writable folder Factorio runs in.
    pub work_dir: PathBuf,
    /// `LastSaveFileLocation`, where the save file dialog starts if it is still valid.
    pub last_save_location: Option<PathBuf>,
}

impl PresetEnv {
    pub fn new(paths: &AppPaths, last_save_location: &str) -> Self {
        let data_dir = paths.user.presets.parent().unwrap_or(Path::new("."));
        Self {
            system: SystemPaths::from_env(),
            assets: paths.assets.clone(),
            presets_dir: paths.user.presets.clone(),
            work_dir: data_dir.join("work"),
            last_save_location: (!last_save_location.is_empty()).then(|| PathBuf::from(last_save_location)),
        }
    }

    /// The valid presets, as after an import.
    pub fn presets(&self) -> Vec<Preset> {
        list_presets(&self.assets.join("presets"), &self.presets_dir)
    }

    #[cfg(test)]
    pub fn for_tests() -> Self {
        Self {
            system: SystemPaths::linux(None),
            assets: PathBuf::from("/assets"),
            presets_dir: PathBuf::from("/data/presets"),
            work_dir: PathBuf::from("/data/work"),
            last_save_location: None,
        }
    }
}
