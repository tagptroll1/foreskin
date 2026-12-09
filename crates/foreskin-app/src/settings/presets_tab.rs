//! The "Presets" tab: the current preset, the others to switch to, and the mods and difficulty
//! of the shown one (read only).

use eframe::egui;
use foreskin_data::load::{Preset, read_preset_info};
use foreskin_data::model::PresetInfo;

use crate::presets::compare::can_compare;

const NEEDS_TWO: &str = "There need to be at least two presets to compare";

pub(super) struct PresetsState {
    /// Every valid preset; the current one is shown above the list instead of in it.
    presets: Vec<Preset>,
    current: String,
    /// The preset picked in the list; `None` shows the current one.
    picked: Option<String>,
    info: PresetInfo,
}

/// What the tab asks for.
pub(super) enum PresetsAction {
    /// Switch to this preset and confirm the form.
    Use(String),
    /// Open the import window.
    Import,
    /// Open the preset comparer with the valid presets.
    Compare,
}

pub(super) fn difficulty(expensive: bool) -> &'static str {
    if expensive { "Expensive" } else { "Normal" }
}

/// "name_version", sorted (`SettingsForm.UpdateModList`).
pub(super) fn mod_lines(info: &PresetInfo) -> Vec<String> {
    let mut lines: Vec<String> = info
        .mod_list
        .iter()
        .flat_map(|mods| mods.iter())
        .map(|(name, version)| format!("{name}_{version}"))
        .collect();
    lines.sort();
    lines
}

impl PresetsState {
    pub(super) fn new(presets: Vec<Preset>, current: &str) -> Self {
        let mut state = Self {
            presets,
            current: current.to_string(),
            picked: None,
            info: PresetInfo::default(),
        };
        state.refresh_info();
        state
    }

    /// The presets after an import.
    pub(super) fn set_presets(&mut self, presets: Vec<Preset>) {
        self.presets = presets;
        self.refresh_info();
    }

    fn shown(&self) -> Option<&Preset> {
        let name = self.picked.as_deref().unwrap_or(&self.current);
        self.presets.iter().find(|p| p.name == name)
    }

    fn refresh_info(&mut self) {
        self.info = self.shown().map(read_preset_info).unwrap_or_default();
    }

    fn pick(&mut self, name: Option<String>) {
        if self.picked != name {
            self.picked = name;
            self.refresh_info();
        }
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui) -> Option<PresetsAction> {
        let mut action = None;
        ui.columns(2, |columns| {
            action = self.list(&mut columns[0]);
            self.details(&mut columns[1]);
        });
        action
    }

    fn list(&mut self, ui: &mut egui::Ui) -> Option<PresetsAction> {
        let mut action = None;
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label("Current:");
                let text = egui::RichText::new(&self.current);
                let text = if self.picked.is_none() { text.strong() } else { text };
                if ui.selectable_label(self.picked.is_none(), text).clicked() {
                    self.pick(None);
                }
            });
            ui.separator();
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                let others: Vec<String> = self
                    .presets
                    .iter()
                    .filter(|p| p.name != self.current)
                    .map(|p| p.name.clone())
                    .collect();
                for name in others {
                    let selected = self.picked.as_deref() == Some(name.as_str());
                    let response = ui.selectable_label(selected, &name);
                    if response.double_clicked() {
                        action = Some(PresetsAction::Use(name));
                    } else if response.clicked() {
                        self.pick(Some(name));
                    }
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                let picked = self.picked.clone();
                let label = if picked.is_some() {
                    "Use This Preset"
                } else {
                    "Current Preset"
                };
                let enabled = picked.is_some();
                let clicked = ui.add_enabled(enabled, egui::Button::new(label)).clicked();
                if clicked && let Some(name) = picked {
                    action = Some(PresetsAction::Use(name));
                }
            });
            if ui.button("Import New Preset From Factorio").clicked() {
                action = Some(PresetsAction::Import);
            }
            let enabled = can_compare(&self.presets);
            let button = ui.add_enabled(enabled, egui::Button::new("Compare Presets"));
            if button.on_disabled_hover_text(NEEDS_TWO).clicked() {
                action = Some(PresetsAction::Compare);
            }
        });
        action
    }

    fn details(&self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.strong("Mods (read-only):");
            egui::ScrollArea::vertical()
                .id_salt("preset-mods")
                .max_height(240.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for line in mod_lines(&self.info) {
                        ui.label(line);
                    }
                });
        });
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.strong("Difficulty (read-only)");
            ui.horizontal(|ui| {
                ui.label("Recipe:");
                ui.label(difficulty(self.info.expensive_recipes));
            });
            ui.horizontal(|ui| {
                ui.label("Technology:");
                ui.label(difficulty(self.info.expensive_technology));
            });
        });
    }
}
