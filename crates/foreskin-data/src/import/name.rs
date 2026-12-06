//! Rules for the name of an imported preset (`PresetImportForm.cs`).

use super::ImportError;

/// `MainForm.DefaultPreset`.
pub const DEFAULT_PRESET: &str = "Factorio 2.0 Vanilla";

pub const MIN_LENGTH: usize = 5;

pub const OVERWRITE_TITLE: &str = "Confirm Overwrite";
pub const OVERWRITE_MESSAGE: &str = "This preset name is already in use. Do you wish to overwrite?";

const EXTRA_CHARS: [char; 6] = ['(', ')', '-', '_', '.', ' '];

/// Drops the characters the name box does not accept.
pub fn filter_preset_name(text: &str) -> String {
    let accepted = |c: &char| c.is_alphanumeric() || EXTRA_CHARS.contains(c);
    text.chars().filter(accepted).collect()
}

/// State of a (filtered) name; the dialog colours the name box by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameStatus {
    /// Moccasin.
    TooShort,
    /// Pink: importing overwrites a preset.
    InUse,
    /// Light green.
    Free,
}

// C# measures UTF-16 code units.
fn length(name: &str) -> usize {
    name.encode_utf16().count()
}

fn same_name(a: &str, b: &str) -> bool {
    a.to_uppercase() == b.to_uppercase()
}

fn in_use<'a>(name: &str, existing: impl IntoIterator<Item = &'a str>) -> bool {
    existing.into_iter().any(|other| same_name(name, other))
}

pub fn name_status<'a>(name: &str, existing: impl IntoIterator<Item = &'a str>) -> NameStatus {
    if length(name) < MIN_LENGTH {
        NameStatus::TooShort
    } else if in_use(name, existing) {
        NameStatus::InUse
    } else {
        NameStatus::Free
    }
}

/// The checks of the OK button. `Ok(true)` asks for [`OVERWRITE_MESSAGE`] to be confirmed.
pub fn check_preset_name<'a>(name: &str, existing: impl IntoIterator<Item = &'a str>) -> Result<bool, ImportError> {
    if length(name) < MIN_LENGTH {
        Err(ImportError::NameTooShort)
    } else if same_name(name, DEFAULT_PRESET) {
        Err(ImportError::DefaultPresetName)
    } else {
        Ok(in_use(name, existing))
    }
}
