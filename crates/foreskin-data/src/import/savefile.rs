//! What a save has researched and enabled, read by running it with the save reader mod
//! (`SavefileLoadForm.cs`). Feed the recipes to
//! [`EnabledSet::from_save_recipes`](crate::enabled::EnabledSet::from_save_recipes).

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use serde_json::Value;

use super::ImportError;
use super::export::section;
use super::mods::{self, SAVE_READER_FILES, SAVE_READER_MOD};
use super::paths::{self, FactorioVersion, SystemPaths};
use super::runner::{self, CancelToken, FactorioRunner, ProcessRunner};
use crate::load::json;
use crate::model::{NameMap, SaveFileInfo};

/// A bundled mod that exports from a save when it instruments the game.
#[derive(Debug, Clone, Copy)]
pub struct InstrumentMod {
    /// Folder name below `<assets>/mods` and the user's `mods`.
    pub folder: &'static str,
    pub name: &'static str,
    pub files: &'static [&'static str],
}

const SAVE_READER: InstrumentMod = InstrumentMod {
    folder: "foremansavereader_2.0.0",
    name: SAVE_READER_MOD,
    files: &SAVE_READER_FILES,
};

/// Where the reader finds its mod and may run Factorio.
#[derive(Debug, Clone)]
pub struct SaveReadContext {
    pub system: SystemPaths,
    /// Bundled assets: `mods/`.
    pub assets_dir: PathBuf,
    /// Writable directory Factorio runs in.
    pub work_dir: PathBuf,
}

/// The display texts are the messages Foreman shows.
#[derive(Debug, thiserror::Error)]
pub enum SaveReadError {
    #[error("Save read cancelled.")]
    Cancelled,
    /// The install named by the log is not a supported Factorio.
    #[error("{0}")]
    UnsupportedVersion(String),
    #[error(
        "File read could not be completed because this instance of Factorio is currently running. Please stop \
         expanding the factory for just a brief moment..."
    )]
    AnotherInstance,
    #[error(
        "Factorio crashed while reading the save file.\n\nThis is usually caused by a mod bug. See \
         factorio-current.log in your Factorio user data folder."
    )]
    Crashed { exit_code: i32 },
    #[error(
        "could not copy foreman save reader mod files (Mods/foremansavereader_2.0.0/) to the factorio mods folder. Reinstall foreman?"
    )]
    CopyMod(#[source] io::Error),
    /// Anything else; the reason goes to the log.
    #[error("Error while reading save file. Try running factorio, opening the save game, saving again, and retrying?")]
    Failed(String),
}

impl SaveReadError {
    /// The message to show, or `None` when the user cancelled.
    pub fn user_message(&self) -> Option<String> {
        match self {
            Self::Cancelled => None,
            other => Some(other.to_string()),
        }
    }
}

fn failed(context: impl std::fmt::Display) -> SaveReadError {
    SaveReadError::Failed(context.to_string())
}

/// The user data directory a save belongs to: the parent of its `saves` ancestor.
pub fn user_data_of_save(save: &Path) -> Option<&Path> {
    let saves = save
        .ancestors()
        .find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("saves")))?;
    saves.parent()
}

/// The executable of the last run, from the `Program arguments` line of `factorio-current.log`.
/// `..` is resolved: Linux Factorio 2.1 logs `<root>/bin/x64/../x64_/factorio` (the `bin/x64`
/// launcher script starts the real binary), and the install root is three levels up.
pub fn executable_from_log(log: &str) -> Option<PathBuf> {
    let quoted = |line: &str| {
        if !line.to_ascii_lowercase().contains("program arguments") {
            return None;
        }
        let rest = &line[line.find('"')? + 1..];
        Some(PathBuf::from(&rest[..rest.find('"')?]))
    };
    log.lines()
        .filter_map(quoted)
        .next_back()
        .map(|exe| without_parent_steps(&exe))
}

/// Lexical: no symlinks are followed, so the path need not exist.
fn without_parent_steps(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir if matches!(out.components().next_back(), Some(Component::Normal(_))) => {
                out.pop();
            }
            _ => out.push(part),
        }
    }
    out
}

/// The folder the save dialog opens in: the remembered one while its user data still has a
/// `factorio-current.log`, else the saves of the first install found.
pub fn default_save_location(system: &SystemPaths, last: Option<&Path>) -> Option<PathBuf> {
    let valid = |dir: &&Path| user_data_of_save(dir).is_some_and(|user| user.join("factorio-current.log").is_file());
    if let Some(last) = last.filter(valid) {
        return Some(last.to_path_buf());
    }
    let install = system.install_locations().into_iter().next()?;
    let user = paths::user_data_path(system, &install).ok()?;
    Some(user.join("saves"))
}

/// The version of the install of an executable `<root>/bin/x64/factorio`, validated.
fn validate_executable(context: &SaveReadContext, exe: &Path) -> Result<FactorioVersion, SaveReadError> {
    let missing = "Could not find factorio.exe. Please select a valid Factorio install location.";
    let root = exe.ancestors().nth(3).filter(|_| exe.is_file());
    let root = root.ok_or_else(|| SaveReadError::UnsupportedVersion(missing.into()))?;
    match paths::validate_install(context.system.platform, root) {
        Ok(version) => Ok(version),
        Err(ImportError::UnsupportedVersion(message)) => Err(SaveReadError::UnsupportedVersion(message)),
        Err(error) => Err(failed(error)),
    }
}

/// Removes an instrument mod however the run ends. Its `mod-list.json` entry stays, as in
/// Foreman.
struct RemoveMod<'a> {
    mods: &'a Path,
    folder: &'a str,
}

impl Drop for RemoveMod<'_> {
    fn drop(&mut self) {
        if let Err(error) = mods::remove_mod_folder(self.mods, self.folder) {
            log::error!("Could not remove the {} mod: {error}", self.folder);
        }
    }
}

/// Parses the output of a save reader run.
pub fn parse_save_output(output: &str) -> Result<SaveFileInfo, SaveReadError> {
    if !output.contains("<<<END-EXPORT-P0>>>") {
        return Err(failed(
            "could not process save file due to export not completing. Mod issue?",
        ));
    }
    let body = section(output, "P0").ok_or_else(|| failed("the save export is incomplete"))?;
    let export: Value = serde_json::from_str(body).map_err(failed)?;
    if !export.is_object() {
        return Err(failed("the save export is not a JSON object"));
    }
    let mut info = SaveFileInfo::default();
    for node in json::array(&export, "mods") {
        if let (Some(name), Some(version)) = (json::string(node, "name"), json::string(node, "version")) {
            add(&mut info.mods, name, version)?;
        }
    }
    for (group, target) in [("technologies", &mut info.technologies), ("recipes", &mut info.recipes)] {
        for node in json::array(&export, group) {
            if let (Some(name), Some(enabled)) = (json::string(node, "name"), json::boolean(node, "enabled")) {
                add(target, name, enabled)?;
            }
        }
    }
    Ok(info)
}

/// A name listed twice fails the read, as in C# (a save without a `player` force lists every
/// force's technologies).
fn add<V>(map: &mut NameMap<V>, name: String, value: V) -> Result<(), SaveReadError> {
    if map.contains_key(&name) {
        return Err(failed(format!("duplicate name \"{name}\" in the save export")));
    }
    map.insert(name, value);
    Ok(())
}

/// Reads the mods, technologies (researched) and recipes (enabled) of a save by running the
/// Factorio that last used its user data directory. Blocks until Factorio ends.
pub fn read_enabled(
    save: &Path,
    context: &SaveReadContext,
    cancel: &CancelToken,
) -> Result<SaveFileInfo, SaveReadError> {
    read_enabled_with(save, context, &ProcessRunner, cancel)
}

/// [`read_enabled`] with a given runner.
pub fn read_enabled_with(
    save: &Path,
    context: &SaveReadContext,
    runner: &dyn FactorioRunner,
    cancel: &CancelToken,
) -> Result<SaveFileInfo, SaveReadError> {
    let result = run_reader(save, context, runner, cancel);
    if let Err(error) = &result {
        log::error!("Error reading save file '{}': {error:?}", save.display());
    }
    result
}

fn run_reader(
    save: &Path,
    context: &SaveReadContext,
    runner: &dyn FactorioRunner,
    cancel: &CancelToken,
) -> Result<SaveFileInfo, SaveReadError> {
    let output = run_instrument_mod(save, context, &SAVE_READER, runner, cancel)?;
    parse_save_output(&output)
}

/// Runs the Factorio that last used the save's user data directory on the save, with a bundled
/// instrument mod installed for the duration of the run, and returns what it printed.
pub fn run_instrument_mod(
    save: &Path,
    context: &SaveReadContext,
    instrument: &InstrumentMod,
    runner: &dyn FactorioRunner,
    cancel: &CancelToken,
) -> Result<String, SaveReadError> {
    let user = user_data_of_save(save).ok_or_else(|| failed("the save is not below a \"saves\" folder"))?;
    let log = fs::read(user.join("factorio-current.log")).map_err(failed)?;
    let exe = executable_from_log(&String::from_utf8_lossy(&log)).unwrap_or_default();
    let version = validate_executable(context, &exe)?;
    let file_name = save.file_name().ok_or_else(|| failed("the save has no file name"))?;

    let mods_dir = user.join("mods");
    fs::create_dir_all(&mods_dir).map_err(failed)?;
    fs::create_dir_all(&context.work_dir).map_err(failed)?;
    let _remove = RemoveMod {
        mods: &mods_dir,
        folder: instrument.folder,
    };
    mods::copy_bundled_mod(&context.assets_dir, instrument.folder, &mods_dir, instrument.files)
        .map_err(SaveReadError::CopyMod)?;
    mods::set_factorio_version(&mods_dir.join(instrument.folder), version).map_err(SaveReadError::CopyMod)?;
    mods::set_mod_state(&mods_dir, instrument.name, true, false).map_err(failed)?;

    let args = runner::instrument_args(instrument.name, file_name);
    let run = runner.run(&exe, &args, &context.work_dir, cancel).map_err(failed)?;
    if run.cancelled {
        return Err(SaveReadError::Cancelled);
    }
    if runner::is_another_instance_running(&run.output) {
        return Err(SaveReadError::AnotherInstance);
    }
    if run.crashed {
        return Err(SaveReadError::Crashed {
            exit_code: run.exit_code,
        });
    }
    Ok(run.output)
}

pub const MISMATCH_TITLE: &str = "Save file mod inconsistencies found!";

/// The OK/Cancel question to ask when the mods of a save differ from those of the preset.
pub fn mod_mismatch_message(preset: &NameMap<String>, save: &NameMap<String>) -> Option<String> {
    let ignored = |name: &str| matches!(name, "foremanexport" | "foremansavereader" | "core");
    let mut missing = Vec::new();
    let mut wrong = Vec::new();
    for (name, version) in preset.iter().filter(|(name, _)| !ignored(name)) {
        match save.get(name) {
            None => missing.push(name),
            Some(found) if found != version => wrong.push(name),
            Some(_) => {}
        }
    }
    let added: Vec<&str> = save
        .iter()
        .map(|(name, _)| name)
        .filter(|name| !ignored(name) && !preset.contains_key(name))
        .collect();
    if missing.is_empty() && wrong.is_empty() && added.is_empty() {
        return None;
    }
    let list = |title: &str, names: &[&str]| {
        if names.is_empty() {
            String::new()
        } else {
            format!("\n{title}: {}", names.join(", "))
        }
    };
    // The "{0}" is printed as is by Foreman.
    Some(format!(
        "selected save file mods do not match preset mods; out of {{0}} mods:{}{}{}\nAre you sure you wish to use this save file?",
        list("Missing Mods", &missing),
        list("Wrong Version Mods", &wrong),
        list("Added Mods", &added),
    ))
}
