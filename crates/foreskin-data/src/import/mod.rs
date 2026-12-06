//! Preset import from a Factorio install: find the game, run it with the Foreman export mod,
//! parse what it prints and write `.pjson`, `.json` and `.dat` (`PresetImportForm.cs`,
//! `Factorio*Helper.cs`, `FactorioPathsProcessor.cs`, `IconCacheProcessor.cs`,
//! `SavefileLoadForm.cs`).
//!
//! Everything here blocks; [`task`] runs an import or a save read on its own thread.

mod error;
pub mod export;
pub mod icons;
pub mod mods;
pub mod name;
pub mod paths;
pub mod preset;
pub mod runner;
pub mod savefile;
pub mod task;

#[cfg(test)]
mod tests;

pub use error::{ImportError, MissingIcons, Phase};
pub use paths::{Platform, SystemPaths};
pub use preset::{ImportRequest, import_preset};
pub use runner::{CancelToken, FactorioRunner, ProcessRunner, RunResult};
