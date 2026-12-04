//! Default quality tiers for presets without the quality feature (`BaselineQualities.cs`).
//! The names match the synthetic qualities of the export mod.

use super::Loader;
use crate::model::{DataObject, Icon, Quality, Rgb};

pub(super) const NORMAL_NAME: &str = "normal";
const UNKNOWN_NAME: &str = "quality-unknown";
const NORMAL_DISPLAY_NAME: &str = "Normal";
const UNKNOWN_DISPLAY_NAME: &str = "Unknown";

/// Fixed label of a baseline tier.
pub fn baseline_display_name(quality_name: &str) -> Option<&'static str> {
    match quality_name {
        NORMAL_NAME => Some(NORMAL_DISPLAY_NAME),
        UNKNOWN_NAME => Some(UNKNOWN_DISPLAY_NAME),
        _ => None,
    }
}

impl Loader<'_> {
    pub(super) fn ensure_baseline_qualities(&mut self) {
        if self.cache.qualities().contains_key(NORMAL_NAME) {
            return;
        }
        self.add_hidden_quality(NORMAL_NAME, NORMAL_DISPLAY_NAME, "a");
        self.add_hidden_quality(UNKNOWN_NAME, UNKNOWN_DISPLAY_NAME, "z");
    }

    fn add_hidden_quality(&mut self, name: &str, display_name: &str, order: &str) {
        let mut quality = Quality::new(name, display_name, order);
        quality.available = false;
        quality.set_enabled(true);
        let icon: Option<(Icon, Rgb)> = self.cached_icon(&format!("icon.q.{name}"));
        if let Some((icon, color)) = icon {
            quality.base.set_icon_and_color(icon, color);
        }
        self.cache.insert_quality(quality);
    }
}
