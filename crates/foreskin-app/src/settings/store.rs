//! `Properties/Settings.settings` as a JSON file, saved on change.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use anyhow::Context;
use foreskin_graph::graph::{Graph, RateUnit};
use foreskin_graph::nodes::NodeDirection;
use foreskin_graph::selectors::{AssemblerStyle, ModuleStyle};
use serde::{Deserialize, Serialize};

use super::carrier::{BeltTier, InserterKind};

/// The entries of the gridline dropdowns after "none".
pub const GRIDLINE_STEPS: i32 = 11;

/// The grid unit of a gridline dropdown position; 0 is no grid.
pub fn grid_unit(index: i32) -> i32 {
    if index > 0 {
        6 << (index.min(GRIDLINE_STEPS) - 1)
    } else {
        0
    }
}

/// Settings Foreman does not have.
#[cfg(test)]
const FORESKIN_ONLY: [&str; 8] = [
    "CheckForUpdates",
    "LastMapSave",
    "InserterHandSize",
    "BulkInserterHandSize",
    "ShowBeltCount",
    "BeltTier",
    "ShowInserterCount",
    "InserterKind",
];

/// The hand sizes a setting may have.
pub const HAND_SIZES: std::ops::RangeInclusive<u32> = 1..=255;

fn one() -> u32 {
    1
}

/// Same names and defaults as `Settings.settings`, then Foreskin's own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Settings {
    pub current_preset_name: String,
    pub default_module_option: i32,
    pub minor_gridlines: i32,
    pub major_gridlines: i32,
    pub alt_gridlines: bool,
    pub show_hidden: bool,
    pub ignore_assembler_status: bool,
    pub dynamic_line_width: bool,
    pub recipe_name_only_filter: bool,
    pub level_of_detail: i32,
    pub default_assembler_option: i32,
    pub default_rate_unit: i32,
    pub last_save_file_location: String,
    pub show_recipe_tool_tip: bool,
    pub show_unavailable: bool,
    pub locked_recipe_editor_position: bool,
    pub node_count_for_simple_view: i32,
    #[serde(rename = "UseRecipeBWfilters")]
    pub use_recipe_bw_filters: bool,
    pub show_warning_arrows: bool,
    pub show_error_arrows: bool,
    pub abbreviate_sci_packs: bool,
    pub round_assembler_count: bool,
    pub enable_extra_productivity_for_non_miners: bool,
    pub show_disconnected_arrows: bool,
    pub default_node_direction: i32,
    #[serde(rename = "FlagOUSuppliedNodes")]
    pub flag_ou_supplied_nodes: bool,
    #[serde(rename = "ShowOUSuppliedArrows")]
    pub show_ou_supplied_arrows: bool,
    pub icons_only_view: bool,
    pub icons_size: i32,
    pub simple_passthrough_nodes: bool,
    pub arrows_on_links: bool,
    pub smart_node_direction: bool,
    pub flag_dark_mode: bool,
    pub upgrade_required: bool,
    pub annot_text_font_family: String,
    pub annot_text_font_size: String,
    pub annot_text_font_style: i32,
    #[serde(rename = "AnnotTextColorARGB")]
    pub annot_text_color_argb: i32,
    #[serde(rename = "AnnotTextBackColorARGB")]
    pub annot_text_back_color_argb: i32,
    pub annot_text_align: i32,
    pub annot_shape_type: i32,
    #[serde(rename = "AnnotShapeFillColorARGB")]
    pub annot_shape_fill_color_argb: i32,
    #[serde(rename = "AnnotShapeBorderColorARGB")]
    pub annot_shape_border_color_argb: i32,
    pub annot_shape_border_width: i32,
    /// The save the map view loaded last.
    pub last_map_save: String,
    /// Items one normal inserter carries per swing, for the map's throughput numbers.
    pub inserter_hand_size: u32,
    /// The same for bulk inserters.
    pub bulk_inserter_hand_size: u32,
    /// Show how many belts the rate of an item tab needs.
    pub show_belt_count: bool,
    pub belt_tier: BeltTier,
    /// Show how many inserters the rate of an item tab needs.
    pub show_inserter_count: bool,
    pub inserter_kind: InserterKind,
    /// Look for a newer release on startup.
    pub check_for_updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            current_preset_name: "Factorio 2.0 Space Age".into(),
            default_module_option: 0,
            minor_gridlines: 0,
            major_gridlines: 0,
            alt_gridlines: false,
            show_hidden: false,
            ignore_assembler_status: false,
            dynamic_line_width: false,
            recipe_name_only_filter: false,
            level_of_detail: 0,
            default_assembler_option: 0,
            default_rate_unit: 0,
            last_save_file_location: String::new(),
            show_recipe_tool_tip: true,
            show_unavailable: false,
            locked_recipe_editor_position: false,
            node_count_for_simple_view: 300,
            use_recipe_bw_filters: true,
            show_warning_arrows: true,
            show_error_arrows: true,
            abbreviate_sci_packs: true,
            round_assembler_count: false,
            enable_extra_productivity_for_non_miners: false,
            show_disconnected_arrows: false,
            default_node_direction: 0,
            flag_ou_supplied_nodes: false,
            show_ou_supplied_arrows: false,
            icons_only_view: false,
            icons_size: 24,
            simple_passthrough_nodes: false,
            arrows_on_links: false,
            smart_node_direction: true,
            flag_dark_mode: false,
            upgrade_required: true,
            annot_text_font_family: "Segoe UI".into(),
            annot_text_font_size: "14".into(),
            annot_text_font_style: 1,
            annot_text_color_argb: -16_777_216,
            annot_text_back_color_argb: 0,
            annot_text_align: 1,
            annot_shape_type: 0,
            annot_shape_fill_color_argb: 5_278_975,
            annot_shape_border_color_argb: -600_016_676,
            annot_shape_border_width: 2,
            last_map_save: String::new(),
            inserter_hand_size: one(),
            bulk_inserter_hand_size: one(),
            show_belt_count: false,
            belt_tier: BeltTier::default(),
            show_inserter_count: false,
            inserter_kind: InserterKind::default(),
            check_for_updates: true,
        }
    }
}

impl Settings {
    /// Replaces out of range values as `MainForm_Load` does.
    pub fn normalize(&mut self) {
        if self.rate_unit_at(self.default_rate_unit).is_none() {
            self.default_rate_unit = 0;
        }
        if ModuleStyle::from_option(self.default_module_option).is_none() {
            self.default_module_option = ModuleStyle::None.option();
        }
        if AssemblerStyle::from_option(self.default_assembler_option).is_none() {
            self.default_assembler_option = AssemblerStyle::WorstNonBurner.option();
        }
        // Low, Medium, High.
        if !(0..=2).contains(&self.level_of_detail) {
            self.level_of_detail = 1;
        }
        if !(0..=1).contains(&self.default_node_direction) {
            self.default_node_direction = 0;
        }
        self.icons_size = self.icons_size.clamp(8, 256);
        // C# throws on a dropdown position that does not exist.
        self.minor_gridlines = self.minor_gridlines.clamp(0, GRIDLINE_STEPS);
        self.major_gridlines = self.major_gridlines.clamp(0, GRIDLINE_STEPS);
        let sizes = (*HAND_SIZES.start(), *HAND_SIZES.end());
        self.inserter_hand_size = self.inserter_hand_size.clamp(sizes.0, sizes.1);
        self.bulk_inserter_hand_size = self.bulk_inserter_hand_size.clamp(sizes.0, sizes.1);
    }

    fn rate_unit_at(&self, index: i32) -> Option<RateUnit> {
        usize::try_from(index).ok().and_then(|i| RateUnit::ALL.get(i).copied())
    }

    pub fn rate_unit(&self) -> RateUnit {
        self.rate_unit_at(self.default_rate_unit).unwrap_or_default()
    }

    /// Sets up a new graph.
    pub fn apply_to_graph(&self, graph: &mut Graph) {
        graph.rate_unit = self.rate_unit();
        graph.module_style = ModuleStyle::from_option(self.default_module_option).unwrap_or_default();
        let assembler = self.default_assembler_option;
        graph.assembler_style = AssemblerStyle::from_option(assembler).unwrap_or_default();
        graph.default_node_direction = if self.default_node_direction == 1 {
            NodeDirection::Down
        } else {
            NodeDirection::Up
        };
        graph.default_to_simple_passthrough_nodes = self.simple_passthrough_nodes;
        graph.enable_extra_productivity_for_non_miners = self.enable_extra_productivity_for_non_miners;
    }

    /// Takes over what a loaded graph file set (`ApplyLoadedGraphUiState`).
    pub fn take_from_graph(&mut self, graph: &Graph) {
        self.enable_extra_productivity_for_non_miners = graph.enable_extra_productivity_for_non_miners;
        self.default_rate_unit = RateUnit::ALL
            .iter()
            .position(|&unit| unit == graph.rate_unit)
            .map_or(0, |i| i as i32);
        self.default_assembler_option = graph.assembler_style.option();
        self.default_module_option = graph.module_style.option();
        self.default_node_direction = i32::from(graph.default_node_direction == NodeDirection::Down);
    }
}

pub struct SettingsStore {
    path: PathBuf,
    values: Settings,
    /// The file holds something we could not read, so keep it before writing over it.
    unreadable: bool,
}

impl SettingsStore {
    /// Reads `path`; a missing or unreadable file gives the defaults.
    pub fn load(path: PathBuf) -> Self {
        let mut unreadable = false;
        let mut failed = |error: &dyn std::fmt::Display| {
            log::error!("Error reading settings '{}': {error}", path.display());
            unreadable = true;
            Settings::default()
        };
        let mut values = match fs::read_to_string(&path) {
            Ok(json) => serde_json::from_str(&json).unwrap_or_else(|error| failed(&error)),
            Err(error) if error.kind() == ErrorKind::NotFound => Settings::default(),
            Err(error) => failed(&error),
        };
        values.normalize();
        Self {
            path,
            values,
            unreadable,
        }
    }

    pub fn get(&self) -> &Settings {
        &self.values
    }

    /// Changes the settings and writes the file if anything differs.
    pub fn update(&mut self, change: impl FnOnce(&mut Settings)) {
        let mut next = self.values.clone();
        change(&mut next);
        if next != self.values {
            self.values = next;
            if let Err(error) = self.save() {
                log::error!("Error saving settings '{}': {error:#}", self.path.display());
            }
        }
    }

    fn save(&mut self) -> anyhow::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        if self.unreadable {
            let mut backup = self.path.clone().into_os_string();
            backup.push(".bak");
            let backup = PathBuf::from(backup);
            match fs::rename(&self.path, &backup) {
                Ok(()) => log::warn!("Kept the unreadable settings as '{}'", backup.display()),
                // Removed since loading: nothing left to keep.
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(error).with_context(|| format!("could not back up to '{}'", backup.display()));
                }
            }
            self.unreadable = false;
        }
        fs::write(&self.path, serde_json::to_string_pretty(&self.values)?)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every entry of the C# file, read from the reference so none is missed.
    #[test]
    fn defaults_match_settings_settings() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../reference/foreman2/Foreman/Properties/Settings.settings"
        );
        // The nix build does not ship the reference.
        let Ok(xml) = fs::read_to_string(path) else {
            return;
        };
        let json = serde_json::to_value(Settings::default()).unwrap();
        let blocks: Vec<&str> = xml.split("<Setting Name=\"").skip(1).collect();
        for block in &blocks {
            let name = block.split('"').next().unwrap();
            let value = block
                .split_once("<Value Profile=\"(Default)\"")
                .and_then(|(_, rest)| rest.strip_prefix('>'))
                .map_or("", |rest| rest.split('<').next().unwrap());
            let actual = match &json[name] {
                serde_json::Value::String(s) => s.clone(),
                serde_json::Value::Bool(true) => "True".into(),
                serde_json::Value::Bool(false) => "False".into(),
                other => other.to_string(),
            };
            assert_eq!(actual, value, "{name}");
        }
        assert_eq!(blocks.len() + FORESKIN_ONLY.len(), json.as_object().unwrap().len());
    }

    #[test]
    fn an_old_settings_file_has_no_last_map_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut old = serde_json::to_value(Settings {
            current_preset_name: "Factorio 2.0 Vanilla".into(),
            ..Settings::default()
        })
        .unwrap();
        for name in FORESKIN_ONLY {
            assert!(old.as_object_mut().unwrap().remove(name).is_some(), "{name}");
        }
        fs::write(&path, old.to_string()).unwrap();

        let mut store = SettingsStore::load(path.clone());
        assert_eq!(store.get().current_preset_name, "Factorio 2.0 Vanilla");
        assert_eq!(store.get().last_map_save, "");
        assert_eq!(store.get().inserter_hand_size, 1);
        assert_eq!(store.get().bulk_inserter_hand_size, 1);
        assert!(!store.get().show_belt_count && !store.get().show_inserter_count);
        assert_eq!(store.get().belt_tier, BeltTier::Yellow);
        assert_eq!(store.get().inserter_kind, InserterKind::Inserter);
        assert!(store.get().check_for_updates);

        store.update(|s| {
            s.check_for_updates = false;
            s.last_map_save = "/saves/base.zip".into();
            s.inserter_hand_size = 3;
            s.show_belt_count = true;
            s.belt_tier = BeltTier::Blue;
            s.show_inserter_count = true;
            s.inserter_kind = InserterKind::Bulk;
        });
        let loaded = SettingsStore::load(path.clone());
        assert!(loaded.get().show_belt_count && loaded.get().show_inserter_count);
        assert_eq!(loaded.get().belt_tier, BeltTier::Blue);
        assert_eq!(loaded.get().inserter_kind, InserterKind::Bulk);
        assert!(!loaded.get().check_for_updates);
        assert_eq!(SettingsStore::load(path.clone()).get().inserter_hand_size, 3);
        assert_eq!(SettingsStore::load(path).get().last_map_save, "/saves/base.zip");
    }

    #[test]
    fn json_round_trip_and_save_on_change() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config/settings.json");
        let mut store = SettingsStore::load(path.clone());
        assert_eq!(store.get(), &Settings::default());

        store.update(|_| {});
        assert!(!path.exists());

        store.update(|s| {
            s.current_preset_name = "Factorio 2.0 Vanilla".into();
            s.default_rate_unit = 3;
            s.flag_ou_supplied_nodes = true;
        });
        let json = fs::read_to_string(&path).unwrap();
        assert!(json.contains("\"FlagOUSuppliedNodes\": true"));
        assert_eq!(SettingsStore::load(path).get(), store.get());
    }

    #[test]
    fn an_unreadable_file_is_backed_up_once() {
        for original in ["{ not json", r#"{"BeltTier":"Plaid"}"#] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("settings.json");
            let backup = dir.path().join("settings.json.bak");
            fs::write(&path, original).unwrap();

            let mut store = SettingsStore::load(path.clone());
            assert_eq!(store.get(), &Settings::default());
            store.update(|_| {});
            assert_eq!(fs::read_to_string(&path).unwrap(), original);
            assert!(!backup.exists());

            store.update(|s| s.default_rate_unit = 1);
            assert_eq!(fs::read_to_string(&backup).unwrap(), original);
            assert_eq!(SettingsStore::load(path.clone()).get().default_rate_unit, 1);

            store.update(|s| s.default_rate_unit = 2);
            assert_eq!(fs::read_to_string(&backup).unwrap(), original);
            assert_eq!(SettingsStore::load(path).get().default_rate_unit, 2);
        }
    }

    #[test]
    fn a_failed_backup_leaves_the_file_until_a_later_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let backup = dir.path().join("settings.json.bak");
        fs::write(&path, "{ not json").unwrap();
        // A file cannot be renamed onto a non-empty directory.
        fs::create_dir(&backup).unwrap();
        fs::write(backup.join("keep"), "").unwrap();

        let mut store = SettingsStore::load(path.clone());
        store.update(|s| s.default_rate_unit = 1);
        assert_eq!(fs::read_to_string(&path).unwrap(), "{ not json");
        assert_eq!(store.get().default_rate_unit, 1);

        fs::remove_dir_all(&backup).unwrap();
        store.update(|s| s.default_rate_unit = 2);
        assert_eq!(fs::read_to_string(&backup).unwrap(), "{ not json");
        assert_eq!(SettingsStore::load(path).get().default_rate_unit, 2);
    }

    #[test]
    fn an_unreadable_file_removed_since_loading_needs_no_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, "{ not json").unwrap();

        let mut store = SettingsStore::load(path.clone());
        fs::remove_file(&path).unwrap();
        store.update(|s| s.default_rate_unit = 1);
        assert_eq!(SettingsStore::load(path).get().default_rate_unit, 1);
        assert!(!dir.path().join("settings.json.bak").exists());
    }

    #[test]
    fn missing_and_valid_files_are_not_backed_up() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        SettingsStore::load(path.clone()).update(|s| s.default_rate_unit = 1);
        SettingsStore::load(path).update(|s| s.default_rate_unit = 2);
        assert!(!dir.path().join("settings.json.bak").exists());
    }

    #[test]
    fn partial_and_out_of_range_values() {
        let json = r#"{"IconsSize":4,"DefaultRateUnit":9,"LevelOfDetail":7}"#;
        let mut settings: Settings = serde_json::from_str(json).unwrap();
        settings.normalize();
        assert_eq!(settings.icons_size, 8);
        assert_eq!(settings.default_rate_unit, 0);
        assert_eq!(settings.level_of_detail, 1);
        assert_eq!(settings.node_count_for_simple_view, 300);
    }

    #[test]
    fn gridline_units_double_from_six() {
        assert_eq!([0, 1, 2, 11].map(grid_unit), [0, 6, 12, 6144]);
    }

    #[test]
    fn graph_settings_round_trip() {
        let settings = Settings {
            default_rate_unit: 2,
            default_assembler_option: 3,
            default_module_option: 1,
            default_node_direction: 1,
            enable_extra_productivity_for_non_miners: true,
            ..Settings::default()
        };
        let mut graph = Graph::new();
        settings.apply_to_graph(&mut graph);
        let mut taken = Settings::default();
        taken.take_from_graph(&graph);
        assert_eq!(taken, settings);
    }
}
