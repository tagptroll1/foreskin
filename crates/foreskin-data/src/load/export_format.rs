//! Version of the foremanexport JSON schema (`PresetExportFormat.cs`). Keep in sync with
//! `FOREMAN_EXPORT_VERSION` in foremanexport `instrument-control.lua`.

use crate::model::DataCache;

pub const VERSION_PROPERTY_NAME: &str = "foreman_export_version";

/// Latest export schema version understood by this build.
pub const CURRENT_VERSION: i32 = 1;

pub const OUTDATED_TITLE: &str = "Preset update recommended";

pub const OUTDATED_MESSAGE: &str = "Your preset was exported with an older version of Foreskin. \
We recommend you regenerate it in the Settings menu to ensure you benefit from our improvements and fixes.";

/// 0 without a cache or for exports that carry no version.
pub fn read_version(cache: Option<&DataCache>) -> i32 {
    cache.map_or(0, |c| c.version)
}

pub fn is_outdated(cache: Option<&DataCache>) -> bool {
    cache.is_none_or(|c| c.version < CURRENT_VERSION)
}

/// Title and text of the warning to show for an outdated preset.
pub fn outdated_warning(cache: Option<&DataCache>) -> Option<(&'static str, &'static str)> {
    is_outdated(cache).then_some((OUTDATED_TITLE, OUTDATED_MESSAGE))
}
