//! The Foreman mods in the user's mods folder (`FactorioBundledModHelper.cs`,
//! `FactorioModListHelper.cs`).

use std::fs;
use std::io;
use std::path::Path;

use serde_json::{Value, json};

use super::paths::FactorioVersion;
use crate::load::json::string;

pub const EXPORT_MOD: &str = "foremanexport";
pub const SAVE_READER_MOD: &str = "foremansavereader";

pub const EXPORT_MOD_FILES: [&str; 3] = ["info.json", "instrument-after-data.lua", "instrument-control.lua"];
pub const SAVE_READER_FILES: [&str; 2] = ["info.json", "instrument-control.lua"];

/// Copies files of `<assets>/mods/<folder>` into `<mods>/<folder>`.
pub fn copy_bundled_mod(assets: &Path, folder: &str, mods: &Path, files: &[&str]) -> io::Result<()> {
    let source = assets.join("mods").join(folder);
    let destination = mods.join(folder);
    fs::create_dir_all(&destination)?;
    for file in files {
        // Not `fs::copy`: it would carry over the read-only mode of installed assets.
        fs::write(destination.join(file), fs::read(source.join(file))?)?;
    }
    Ok(())
}

/// Marks a copied mod for the installed Factorio. Factorio loads no mod made for another minor
/// version (2.1 refuses `"factorio_version": "2.0"`), and the bundled mods serve all of 2.x.
pub fn set_factorio_version(mod_dir: &Path, version: FactorioVersion) -> io::Result<()> {
    let path = mod_dir.join("info.json");
    let mut info: Value = serde_json::from_str(&fs::read_to_string(&path)?)?;
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "info.json is not a JSON object");
    let target = format!("{}.{}", version.major, version.minor);
    info.as_object_mut()
        .ok_or_else(invalid)?
        .insert("factorio_version".into(), Value::String(target));
    fs::write(path, serde_json::to_string_pretty(&info)?)
}

/// Removes `<mods>/<folder>` if it is there.
pub fn remove_mod_folder(mods: &Path, folder: &str) -> io::Result<()> {
    let path = mods.join(folder);
    if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        Ok(())
    }
}

/// Switches a mod in `mod-list.json`. Enabling adds a missing entry; disabling can remove it.
/// An unreadable list is an error and is left alone; a failed write is only logged.
pub fn set_mod_state(mods: &Path, name: &str, enabled: bool, remove_when_disabled: bool) -> io::Result<()> {
    let path = mods.join("mod-list.json");
    let mut list: Value = if path.is_file() {
        let text = fs::read_to_string(&path)?;
        serde_json::from_str(text.trim_start_matches('\u{feff}'))?
    } else {
        json!({})
    };
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "mod-list.json is not a JSON object");
    let root = list.as_object_mut().ok_or_else(invalid)?;
    let entries = root.entry("mods").or_insert(Value::Null);
    if !entries.is_array() {
        *entries = json!([]);
    }
    if let Value::Array(entries) = entries {
        let found = entries.iter().position(|e| string(e, "name").as_deref() == Some(name));
        match found {
            None if enabled => entries.push(json!({"name": name, "enabled": true})),
            Some(at) if !enabled && remove_when_disabled => {
                entries.remove(at);
            }
            Some(at) => entries[at]["enabled"] = Value::Bool(enabled),
            None => {}
        }
    }
    let text = serde_json::to_string_pretty(&list)?;
    if let Err(error) = fs::write(&path, text) {
        log::error!("Failed to update mod-list.json at {}: {error}", path.display());
    }
    Ok(())
}
