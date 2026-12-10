//! Why an import failed. The display texts are the messages Foreman shows.

use std::fmt;
use std::io;
use std::path::PathBuf;

/// The Factorio run a crash happened in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    CreateSave,
    Export,
}

impl fmt::Display for Phase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::CreateSave => "creating the test save for preset export",
            Self::Export => "running the preset export scripts",
        })
    }
}

/// Images the icon processing could not load. The user decides whether to keep the preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissingIcons {
    pub failed: usize,
    pub total: usize,
}

impl MissingIcons {
    pub const TITLE: &str = "Confirm Preset Import";

    /// The yes/no question to ask.
    pub fn message(self) -> String {
        format!(
            "{}/{} images that were processed for icons were not found and thus some icons are likely \
             wrong/empty. Do you still wish to continue with the preset import?",
            self.failed, self.total
        )
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// The user cancelled; Foreman shows nothing.
    #[error("Import cancelled.")]
    Cancelled,
    /// The user did not want a preset with missing icons; Foreman shows nothing.
    #[error("Import cancelled because of missing icons.")]
    MissingIconsDeclined,
    #[error("That directory doesn't seem to exist")]
    InstallDirMissing,
    #[error("Couldnt find factorio.exe (/bin/x64/factorio.exe) - please select a valid Factorio install location")]
    ExecutableMissing,
    /// The install fails [`validate_install`](super::paths::validate_install).
    #[error("{0}")]
    UnsupportedVersion(String),
    #[error("Preset name has to be longer than 5!")]
    NameTooShort,
    #[error("Cant overwrite default preset!")]
    DefaultPresetName,
    #[error("Couldnt auto-locate the mods folder - please manually locate the folder")]
    ModsFolderNotFound,
    #[error(
        "Insufficient access to the factorio mods folder. Please ensure factorio mods are in an accessible \
         folder, or launch Foreskin with Administrator privileges."
    )]
    ModsFolderDenied(#[source] io::Error),
    #[error("Unknown error trying to access factorio mods folder. Sorry")]
    ModsFolder(#[source] io::Error),
    #[error(
        "Insufficient access to copy foreman export mod files (Mods/{name}/) to the factorio mods folder. \
         Please ensure factorio mods are in an accessible folder, or launch Foreskin with Administrator privileges."
    )]
    CopyModDenied { name: String, source: io::Error },
    #[error("could not copy foreman export mod files (Mods/{name}/) to the factorio mods folder. Reinstall foreman?")]
    CopyMod { name: String, source: io::Error },
    #[error(
        "Foreskin export could not be completed because this instance of Factorio is currently running. Please \
         stop expanding the factory for just a brief moment and let the export commence in peace!"
    )]
    AnotherInstance,
    #[error(
        "Factorio crashed while {phase}.\n\nThis is usually caused by a bug in one of your enabled mods, not by \
         Foreskin. Open factorio-current.log in your Factorio user data folder for details, then try disabling \
         mods until Factorio can start a new game with the same mod list."
    )]
    Crashed { phase: Phase, exit_code: i32 },
    #[error(
        "Factorio did not create the test save (temp-save.zip) needed for preset export.\n\nFactorio may have \
         crashed or exited early. Check factorio-current.log in your Factorio user data folder and try disabling \
         mods until you can create a new game with the same mod list."
    )]
    NoTestSave { exit_code: i32 },
    #[error(
        "Foreskin export could not finish because Factorio could not load the test save (temp-save.zip). The save \
         may not have been created in the previous step; check factorio-current.log for crashes or errors."
    )]
    TestSaveNotLoaded,
    #[error(
        "Foreskin export could not be completed - possible mod conflict detected. Please run Factorio and ensure \
         it can successfully load to menu before retrying."
    )]
    ModConflict,
    #[error("Foreskin export could not be completed - unknown json parsing error.\nSorry")]
    Parse(String),
    #[error("Mod inconsistency detected. Try to see if launching Factorio gives an error?")]
    ModInconsistency,
    #[error("Could not run Factorio ({}): {source}", path.display())]
    Launch { path: PathBuf, source: io::Error },
    #[error("preset file {}: {source}", path.display())]
    Io { path: PathBuf, source: io::Error },
    #[error(transparent)]
    Icons(#[from] crate::icons::IconError),
}

impl ImportError {
    /// The message to show, or `None` when the user caused it.
    pub fn user_message(&self) -> Option<String> {
        match self {
            Self::Cancelled | Self::MissingIconsDeclined => None,
            other => Some(other.to_string()),
        }
    }

    pub(super) fn io(path: impl Into<PathBuf>) -> impl FnOnce(io::Error) -> Self {
        let path = path.into();
        move |source| Self::Io { path, source }
    }
}
