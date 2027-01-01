//! The user-visible messages of `MainForm` and `ProductionGraphViewer`, shown as modal windows
//! (`UserMessages.cs`).

pub const CONFIRM_TITLE: &str = "Are you sure?";
pub const UNSAVED: &str = "The current graph hasn't been saved!\nIf you continue, you will lose it forever!";
pub const MODIFIED: &str = "The current graph has been modified!\nDo you wish to save before continuing?";
pub const UNSAVED_TEMPLATE: &str =
    "The template being edited has unsaved changes!\nIf you continue, you will lose them forever!";
pub const SAVE_FAILED: &str = "Could not save this file. See log for more details";
pub const LOAD_FAILED: &str = "This save file is too old or corrupt. Try opening it in the previous Foreman \
     release and saving it again, then open the new file here.";
pub const IMPORT_FAILED: &str = "Could not import this file. See log for more details.";
pub const DEFAULT_PRESET_REMOVED: &str =
    "The default preset (Factorio 2.0 Vanilla) has been removed. Please re-install / re-download Foreskin";

pub const UPDATE_CHECK_FAILED: &str = "Could not check for updates. See log for more details";
pub const START_FAILED: &str = "Could not start the new version. See log for more details";

/// `current` is shown in the tag format, like the version label.
pub fn up_to_date(current: foreskin_update::Version) -> String {
    format!("Foreskin {current} is up to date.")
}

pub fn preset_removed(name: &str) -> String {
    format!("The current preset ({name}) has been removed. Switching to the default preset (Factorio 2.0 Vanilla)")
}

pub fn preset_corrupt(name: &str) -> String {
    format!("The current preset ({name}) is corrupt. Switching to the default preset (Factorio 2.0 Vanilla)")
}

pub fn default_preset_corrupt(name: &str) -> String {
    format!("The default preset ({name}) is corrupt. No Preset is loaded!")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub title: String,
    pub text: String,
}

impl Message {
    pub fn new(text: impl Into<String>) -> Self {
        Self::titled("", text)
    }

    pub fn titled(title: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            text: text.into(),
        }
    }
}
