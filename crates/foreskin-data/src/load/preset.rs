//! Preset files and the merged preset document (`PresetProcessor.PrepPreset`,
//! `ReadPresetInfo`).

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::{LoadError, Result, json};
use crate::model::{NameMap, PresetInfo};

/// A preset on disk: `<dir>/<name>.pjson` (or `.pjson.zst`), `.json` overrides, `.dat` icons.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preset {
    pub name: String,
    pub dir: PathBuf,
}

impl Preset {
    pub fn new(name: impl Into<String>, dir: impl Into<PathBuf>) -> Self {
        Self {
            name: name.into(),
            dir: dir.into(),
        }
    }

    // Names contain dots, so `Path::with_extension` would cut them.
    fn path(&self, extension: &str) -> PathBuf {
        self.dir.join(format!("{}{extension}", self.name))
    }

    /// The plain export, else the compressed one if only that exists.
    pub fn export_path(&self) -> PathBuf {
        let plain = self.path(".pjson");
        let compressed = self.path(".pjson.zst");
        if !plain.is_file() && compressed.is_file() {
            compressed
        } else {
            plain
        }
    }

    pub fn custom_path(&self) -> PathBuf {
        self.path(".json")
    }

    pub fn icon_cache_path(&self) -> PathBuf {
        self.path(".dat")
    }
}

fn read_json_object(path: &Path) -> Result<Value> {
    let io = |source| LoadError::Io {
        path: path.to_path_buf(),
        source,
    };
    let mut bytes = fs::read(path).map_err(io)?;
    if path.extension().is_some_and(|e| e == "zst") {
        bytes = zstd::stream::decode_all(bytes.as_slice()).map_err(io)?;
    }
    let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    let value: Value = serde_json::from_slice(text).map_err(|source| LoadError::Json {
        path: path.to_path_buf(),
        source,
    })?;
    if value.is_object() {
        Ok(value)
    } else {
        Err(LoadError::NotAnObject(path.to_path_buf()))
    }
}

/// The export with the custom overrides merged in.
pub fn prep_preset(preset: &Preset) -> Result<Value> {
    let mut data = read_json_object(&preset.export_path())?;
    let custom = preset.custom_path();
    if custom.is_file() {
        json::merge_preset_overlay(&mut data, &read_json_object(&custom)?);
    }
    Ok(data)
}

/// Mod list and difficulty of a preset, without the custom overrides.
pub fn read_preset_info(preset: &Preset) -> PresetInfo {
    let path = preset.export_path();
    if !path.is_file() {
        return PresetInfo::default();
    }
    let info = read_json_object(&path).and_then(|data| {
        let mut mods = NameMap::default();
        for node in json::array(&data, "mods") {
            if let (Some(name), Some(version)) = (json::string(node, "name"), json::string(node, "version")) {
                super::ensure_new(&mods, &name)?;
                mods.insert(name, version);
            }
        }
        let difficulty = |at: usize| {
            let list = json::get(&data, "difficulty").and_then(Value::as_array);
            list.and_then(|l| l.get(at)).and_then(json::int_value) == Some(1)
        };
        Ok(PresetInfo {
            mod_list: Some(mods),
            expensive_recipes: difficulty(0),
            expensive_technology: difficulty(1),
        })
    });
    info.unwrap_or_else(|error| {
        log::error!("Failed to read preset info from {}: {error}", path.display());
        let mut mods = NameMap::default();
        mods.insert("ERROR READING PRESET!", String::new());
        PresetInfo {
            mod_list: Some(mods),
            ..PresetInfo::default()
        }
    })
}
