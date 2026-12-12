//! Reads the map of a save by running Factorio with the `foreskinmap` mod.

mod parse;
mod raw;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use foreskin_data::import::savefile::{
    InstrumentMod, SaveReadContext, SaveReadError, run_instrument_mod, user_data_of_save,
};
use foreskin_data::import::{CancelToken, FactorioRunner};

pub use parse::parse_export;

use crate::snapshot::MapSnapshot;

/// The bundled mod that exports the map.
pub const MAP_MOD: InstrumentMod = InstrumentMod {
    folder: "foreskinmap_1.0.0",
    name: "foreskinmap",
    files: &["info.json", "instrument-control.lua", "instrument-after-data.lua"],
};

/// Where the mod writes, below the user data directory's `script-output`.
const OUTPUT_FOLDER: &str = "foreskin-map";

#[derive(Debug, thiserror::Error)]
pub enum MapReadError {
    #[error("Map load cancelled.")]
    Cancelled,
    /// The install named by the log is not a supported Factorio.
    #[error("{0}")]
    UnsupportedVersion(String),
    #[error("Factorio is running. Close the game and load the map again.")]
    AnotherInstance,
    #[error(
        "Factorio crashed while reading the map.\n\nThis is usually caused by a mod bug. See factorio-current.log \
         in your Factorio user data folder."
    )]
    Crashed { exit_code: i32 },
    #[error(
        "Could not copy the map reader mod (mods/foreskinmap_1.0.0/) to the Factorio mods folder. Reinstall Foreskin?"
    )]
    CopyMod(#[source] io::Error),
    /// Anything else; the reason goes to the log.
    #[error("Error while reading the map. Try opening the save in Factorio, saving again, and retrying.")]
    Failed(String),
}

impl MapReadError {
    /// The message to show, or `None` when the user cancelled.
    pub fn user_message(&self) -> Option<String> {
        match self {
            Self::Cancelled => None,
            other => Some(other.to_string()),
        }
    }

    pub(crate) fn failed(context: impl std::fmt::Display) -> Self {
        Self::Failed(context.to_string())
    }
}

impl From<SaveReadError> for MapReadError {
    fn from(error: SaveReadError) -> Self {
        match error {
            SaveReadError::Cancelled => Self::Cancelled,
            SaveReadError::UnsupportedVersion(message) => Self::UnsupportedVersion(message),
            SaveReadError::AnotherInstance => Self::AnotherInstance,
            SaveReadError::Crashed { exit_code } => Self::Crashed { exit_code },
            SaveReadError::CopyMod(source) => Self::CopyMod(source),
            SaveReadError::Failed(reason) => Self::Failed(reason),
        }
    }
}

fn remove_output(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Removes the exported files however the read ends.
struct RemoveOutput(PathBuf);

impl Drop for RemoveOutput {
    fn drop(&mut self) {
        if let Err(error) = remove_output(&self.0) {
            log::error!("Could not remove {}: {error}", self.0.display());
        }
    }
}

/// Runs Factorio on the save and parses what the mod exports. Blocks until Factorio ends.
pub fn read_map(
    save: &Path,
    context: &SaveReadContext,
    runner: &dyn FactorioRunner,
    cancel: &CancelToken,
) -> Result<MapSnapshot, MapReadError> {
    Ok(read_with_sprites(save, context, runner, cancel, &mut || {})?.snapshot)
}

/// Everything one run of the mod exports.
pub(crate) struct Export {
    pub snapshot: MapSnapshot,
    /// The text of `sprites.jsonl`, if the data stage wrote it.
    pub sprites: Option<String>,
}

/// [`read_map`] keeping the sprite definitions. `parsing` is called once Factorio has ended.
pub(crate) fn read_with_sprites(
    save: &Path,
    context: &SaveReadContext,
    runner: &dyn FactorioRunner,
    cancel: &CancelToken,
    parsing: &mut dyn FnMut(),
) -> Result<Export, MapReadError> {
    let result = run_and_parse(save, context, runner, cancel, parsing);
    if let Err(error) = &result {
        log::error!("Error reading the map of '{}': {error:?}", save.display());
    }
    result
}

fn run_and_parse(
    save: &Path,
    context: &SaveReadContext,
    runner: &dyn FactorioRunner,
    cancel: &CancelToken,
    parsing: &mut dyn FnMut(),
) -> Result<Export, MapReadError> {
    let user =
        user_data_of_save(save).ok_or_else(|| MapReadError::failed("the save is not below a \"saves\" folder"))?;
    let output = user.join("script-output").join(OUTPUT_FOLDER);
    // The mod appends, so left over files would corrupt the export.
    remove_output(&output).map_err(MapReadError::failed)?;
    let _remove = RemoveOutput(output.clone());
    run_instrument_mod(save, context, &MAP_MOD, runner, cancel)?;
    parsing();
    let snapshot = parse_export(&output)?;
    let sprites = fs::read_to_string(output.join("sprites.jsonl"))
        .map_err(|error| log::warn!("No sprites were exported: {error}"))
        .ok();
    Ok(Export { snapshot, sprites })
}
