//! Plain information packages (`InfoPackageClasses.cs`, `Preset` from `MainForm.cs`).

use std::cmp::Ordering;

use super::NameMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preset {
    pub name: String,
    pub is_currently_selected: bool,
    pub is_default_preset: bool,
}

#[derive(Debug, Clone, Default)]
pub struct SaveFileInfo {
    /// Mod name -> version.
    pub mods: NameMap<String>,
    pub technologies: NameMap<bool>,
    pub recipes: NameMap<bool>,
}

#[derive(Debug, Clone, Default)]
pub struct PresetInfo {
    /// Mod name -> version.
    pub mod_list: Option<NameMap<String>>,
    pub expensive_recipes: bool,
    pub expensive_technology: bool,
}

/// What a preset lacks to load a given graph.
#[derive(Debug, Clone)]
pub struct PresetErrorPackage {
    pub preset: Preset,
    pub required_mods: Vec<String>,
    pub required_items: Vec<String>,
    pub required_recipes: Vec<String>,
    pub required_planting: Vec<String>,
    pub required_qualities: Vec<String>,
    pub missing_recipes: Vec<String>,
    pub incorrect_recipes: Vec<String>,
    pub valid_missing_recipes: Vec<String>,
    pub missing_items: Vec<String>,
    // Spoil and burn results are item data and are not checked.
    pub missing_planting: Vec<String>,
    pub valid_missing_planting: Vec<String>,
    pub incorrect_planting: Vec<String>,
    pub missing_qualities: Vec<String>,
    /// `mod-name|version`
    pub missing_mods: Vec<String>,
    /// `mod-name|version`
    pub added_mods: Vec<String>,
    /// `mod-name|expected-version|preset-version`
    pub wrong_version_mods: Vec<String>,
}

impl PresetErrorPackage {
    pub fn new(preset: Preset) -> Self {
        Self {
            preset,
            required_mods: Vec::new(),
            required_items: Vec::new(),
            required_recipes: Vec::new(),
            required_planting: Vec::new(),
            required_qualities: Vec::new(),
            missing_recipes: Vec::new(),
            incorrect_recipes: Vec::new(),
            valid_missing_recipes: Vec::new(),
            missing_items: Vec::new(),
            missing_planting: Vec::new(),
            valid_missing_planting: Vec::new(),
            incorrect_planting: Vec::new(),
            missing_qualities: Vec::new(),
            missing_mods: Vec::new(),
            added_mods: Vec::new(),
            wrong_version_mods: Vec::new(),
        }
    }

    /// Missing or incorrect data objects.
    pub fn mi_count(&self) -> usize {
        self.missing_recipes.len()
            + self.incorrect_recipes.len()
            + self.missing_items.len()
            + self.missing_planting.len()
            + self.incorrect_planting.len()
            + self.missing_qualities.len()
    }

    pub fn error_count(&self) -> usize {
        self.mi_count() + self.missing_mods.len() + self.added_mods.len() + self.wrong_version_mods.len()
    }

    /// C# `CompareTo`: increasing severity (missing mods, added mods, then objects).
    pub fn compare_severity(&self, other: &Self) -> Ordering {
        self.missing_mods
            .len()
            .cmp(&other.missing_mods.len())
            .then_with(|| self.added_mods.len().cmp(&other.added_mods.len()))
            .then_with(|| self.mi_count().cmp(&other.mi_count()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn severity_orders_mods_before_objects() {
        let preset = Preset {
            name: "p".into(),
            is_currently_selected: false,
            is_default_preset: false,
        };
        let mut a = PresetErrorPackage::new(preset.clone());
        let mut b = PresetErrorPackage::new(preset);
        a.missing_items = vec!["x".into(), "y".into()];
        a.wrong_version_mods = vec!["m|1|2".into()];
        b.added_mods = vec!["m|1".into()];
        assert_eq!(a.mi_count(), 2);
        assert_eq!(a.error_count(), 3);
        assert_eq!(a.compare_severity(&b), Ordering::Less);
        b.added_mods.clear();
        assert_eq!(a.compare_severity(&b), Ordering::Greater);
    }
}
