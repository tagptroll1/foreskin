//! Maps `__mod__/file` paths to files in mod folders, mod zips and the game's data folder
//! (`IconCacheProcessor.PrepareModPaths` and `LoadImageFromMod`).

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use image::RgbaImage;

use super::zip::{ZipArchive, ZipEntry};
use crate::import::CancelToken;
use crate::model::NameMap;

/// Mods that ship with the game, in its data folder.
const BUILT_IN: [&str; 5] = ["core", "base", "elevated-rails", "quality", "space-age"];

/// Lowercase, single `/` separators (Factorio ignores repeated ones).
pub(super) fn normalize(path: &str) -> String {
    let mut result = path.to_lowercase().replace('\\', "/");
    while result.contains("//") {
        result = result.replace("//", "/");
    }
    result
}

#[derive(Default)]
pub struct ModSources {
    /// `__mod__` -> its folder.
    folders: HashMap<String, PathBuf>,
    archives: Vec<ZipArchive>,
    /// Normalised `__mod__/file` -> archive and entry.
    files: HashMap<String, (usize, ZipEntry)>,
}

/// The version of a mod as numbers without leading zeros.
fn version_parts(version: &str) -> Option<Vec<String>> {
    let part = |p: &str| p.trim().parse::<i32>().ok().map(|n| n.to_string());
    version.split('.').map(part).collect()
}

/// Matches `<mod>_<version><suffix>` anywhere in `name`, like Foreman's regex: version
/// numbers may have leading zeros and every `.` matches any character.
fn matches_versioned(name: &str, mod_name: &str, version: &[String], zip: bool) -> bool {
    fn numbers(rest: &str, version: &[String], zip: bool) -> bool {
        let Some((first, others)) = version.split_first() else {
            return !zip || any_char(rest).is_some_and(|r| r.starts_with("zip"));
        };
        // `0*N`: try every number of leading zeros.
        let zeros = rest.len() - rest.trim_start_matches('0').len();
        (0..=zeros).any(|skip| {
            let Some(after) = rest[skip..].strip_prefix(first.as_str()) else {
                return false;
            };
            if others.is_empty() {
                numbers(after, others, zip)
            } else {
                any_char(after).is_some_and(|r| numbers(r, others, zip))
            }
        })
    }
    fn any_char(text: &str) -> Option<&str> {
        let mut chars = text.chars();
        chars.next().map(|_| chars.as_str())
    }
    let prefix = format!("{mod_name}_");
    name.char_indices().any(|(at, _)| {
        name[at..]
            .strip_prefix(&prefix)
            .is_some_and(|rest| numbers(rest, version, zip))
    })
}

fn file_name_lowercase(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().to_lowercase())
}

impl ModSources {
    /// Looks for a folder `<mod>_<version>`, a folder `<mod>`, then a zip `<mod>_<version>.zip`.
    /// `mods` has lowercase names. `None` if a mod that is not part of the game is missing, a
    /// zip cannot be read, or on cancel.
    pub fn prepare(mods: &NameMap<String>, mods_dir: &Path, data_dir: &Path, cancel: &CancelToken) -> Option<Self> {
        let mut entries: Vec<PathBuf> = match fs::read_dir(mods_dir) {
            Ok(list) => list.filter_map(|e| e.ok().map(|e| e.path())).collect(),
            Err(error) => {
                log::error!("Cannot list {}: {error}", mods_dir.display());
                return None;
            }
        };
        entries.sort();
        let (folders, files): (Vec<_>, Vec<_>) = entries.into_iter().partition(|p| p.is_dir());

        let mut sources = Self::default();
        for (name, version) in mods.iter() {
            if cancel.is_cancelled() {
                return None;
            }
            let Some(version) = version_parts(version) else {
                log::error!("Mod {name} has the unreadable version \"{version}\".");
                return None;
            };
            let versioned = |p: &&PathBuf| matches_versioned(&file_name_lowercase(p), name, &version, false);
            let folder = folders
                .iter()
                .find(versioned)
                .or_else(|| folders.iter().find(|p| file_name_lowercase(p) == *name));
            let key = format!("__{name}__");
            if let Some(folder) = folder {
                sources.folders.insert(key, folder.clone());
                continue;
            }
            let zip = files
                .iter()
                .find(|p| matches_versioned(&file_name_lowercase(p), name, &version, true));
            match zip {
                Some(zip) => {
                    if let Err(error) = sources.add_archive(&key, zip) {
                        log::error!("Cannot read {}: {error}", zip.display());
                        return None;
                    }
                }
                None if BUILT_IN.contains(&name) => {}
                None => return None,
            }
        }
        for name in BUILT_IN {
            sources.folders.insert(format!("__{name}__"), data_dir.join(name));
        }
        Some(sources)
    }

    /// Whatever the top folder in the zip is called, it stands for the mod.
    fn add_archive(&mut self, key: &str, path: &Path) -> io::Result<()> {
        let (archive, entries) = ZipArchive::open(path)?;
        let index = self.archives.len();
        self.archives.push(archive);
        for entry in entries {
            if entry.name.ends_with('/') {
                continue;
            }
            let inner = entry.name.split_once('/').map(|(_, rest)| rest);
            let full = inner.map_or_else(|| key.to_string(), |rest| format!("{key}/{rest}"));
            self.files.entry(normalize(&full)).or_insert((index, entry));
        }
        Ok(())
    }

    /// Decodes the image behind a `__mod__/file` path. Case does not matter.
    pub fn read(&mut self, path: &str) -> Result<RgbaImage, String> {
        let wanted = normalize(path);
        let (origin, file) = wanted
            .get(2..)
            .and_then(|rest| rest.find("__"))
            .and_then(|at| Some((wanted.get(..at + 4)?, wanted.get(at + 5..)?)))
            .ok_or("not a mod path")?;
        let bytes = if let Some(folder) = self.folders.get(origin) {
            let original = path.replace('\\', "/");
            let parts = original.split('/').filter(|p| !p.is_empty()).skip(1);
            let found = find_file(folder, parts).unwrap_or_else(|| folder.join(file));
            fs::read(found).map_err(|e| e.to_string())?
        } else if let Some((archive, entry)) = self.files.get(&wanted) {
            self.archives[*archive].read(entry).map_err(|e| e.to_string())?
        } else {
            return Err("not found in the mod folders".into());
        };
        let image = image::load_from_memory(&bytes).map_err(|e| e.to_string())?;
        Ok(image.into_rgba8())
    }
}

/// Follows `parts` below `folder`, ignoring case where the exact name is not there (Windows
/// does by itself, Linux does not).
fn find_file<'a>(folder: &Path, parts: impl Iterator<Item = &'a str>) -> Option<PathBuf> {
    let mut path = folder.to_path_buf();
    for part in parts {
        let exact = path.join(part);
        path = if exact.exists() {
            exact
        } else {
            let wanted = part.to_lowercase();
            let mut entries = fs::read_dir(&path).ok()?.filter_map(|e| e.ok().map(|e| e.path()));
            entries.find(|p| file_name_lowercase(p) == wanted)?
        };
    }
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versioned_names_allow_leading_zeros() {
        let version = version_parts("1.2.03").unwrap();
        assert!(matches_versioned("mod_1.2.3", "mod", &version, false));
        assert!(matches_versioned("mod_01.002.0003", "mod", &version, false));
        assert!(matches_versioned("mod_1.2.3.zip", "mod", &version, true));
        assert!(matches_versioned("big-mod_1.2.30", "mod", &version, false));
        assert!(!matches_versioned("mod_1.2.4", "mod", &version, false));
        assert!(!matches_versioned("mod_1.2.3", "mod", &version, true));
        assert!(matches_versioned(
            "mod_0.0.10",
            "mod",
            &version_parts("0.0.10").unwrap(),
            false
        ));
        assert!(version_parts("1.x").is_none());
    }
}
