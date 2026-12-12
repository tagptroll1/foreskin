//! The settings window (`SettingsForm`): tabs for presets, enabled objects and graph options.

use eframe::egui;
use foreskin_data::enabled::SciencePackSelection;
use foreskin_data::load::Preset;
use foreskin_data::model::DataCache;
use foreskin_graph::graph::Graph;

use super::enabled_tab::{EnabledAction, EnabledState};
use super::options::SettingsOptions;
use super::presets_tab::{PresetsAction, PresetsState};
use super::science::{self, ScienceOutcome};
use super::store::Settings;
use super::{graph_tab, map_tab};
use crate::icons::IconTextures;
use crate::presets::PresetEnv;
use crate::presets::compare::CompareWindow;
use crate::presets::import::{AfterImport, ImportOutcome, ImportWindow, SWITCH_QUESTION, after_import, listed_name};
use crate::presets::savefile::{SaveOutcome, SaveReadWindow};

const SIZE: egui::Vec2 = egui::vec2(780.0, 600.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Presets,
    EnabledObjects,
    GraphOptions,
    Map,
}

const TABS: [(Tab, &str); 4] = [
    (Tab::Presets, "Presets"),
    (Tab::EnabledObjects, "Enabled Objects"),
    (Tab::GraphOptions, "Graph Options"),
    (Tab::Map, "Map"),
];

/// How the window was closed.
pub enum Outcome {
    Confirm(Box<SettingsOptions>),
    Cancel,
}

pub struct SettingsWindow {
    options: SettingsOptions,
    tab: Tab,
    presets: PresetsState,
    enabled: EnabledState,
    science: Option<SciencePackSelection>,
    env: PresetEnv,
    current_preset: String,
    import: Option<ImportWindow>,
    save: Option<SaveReadWindow>,
    compare: Option<CompareWindow>,
    /// The folder of the last save read, for the main window to remember.
    save_directory: Option<String>,
    /// A freshly imported preset the user may switch to.
    switch_to: Option<String>,
    notice: Option<String>,
}

impl SettingsWindow {
    /// Opens with the values the app has now; `presets` are the valid ones.
    pub fn open(settings: &Settings, graph: &Graph, data: &DataCache, presets: Vec<Preset>, env: PresetEnv) -> Self {
        let mut options = SettingsOptions::current(settings, graph, data);
        options.clamp();
        Self {
            presets: PresetsState::new(presets, &settings.current_preset_name),
            options,
            tab: Tab::Presets,
            enabled: EnabledState::new(),
            science: None,
            env,
            current_preset: settings.current_preset_name.clone(),
            import: None,
            save: None,
            compare: None,
            save_directory: None,
            switch_to: None,
            notice: None,
        }
    }

    /// The folder of a save that was read since the last call (`LastSaveFileLocation`).
    pub fn take_save_directory(&mut self) -> Option<String> {
        self.save_directory.take()
    }

    fn confirm(&self) -> Outcome {
        Outcome::Confirm(Box::new(self.options.clone()))
    }

    /// The windows opened from the tabs; a finished import can confirm the settings.
    fn show_subwindows(&mut self, ctx: &egui::Context, data: &DataCache) -> Option<Outcome> {
        if let Some(window) = &mut self.import {
            match window.show(ctx) {
                Some(ImportOutcome::Imported(name)) => {
                    self.import = None;
                    let presets = self.env.presets();
                    let name = listed_name(&presets, &name);
                    self.presets.set_presets(presets);
                    match after_import(&self.current_preset, &name) {
                        AfterImport::Reload => {
                            self.options.require_reload = true;
                            return Some(self.confirm());
                        }
                        AfterImport::AskSwitch => self.switch_to = Some(name),
                    }
                }
                Some(ImportOutcome::Cancelled) => self.import = None,
                None => {}
            }
        }
        if let Some(name) = self.switch_to.clone() {
            let answer = egui::Modal::new(egui::Id::unique("import-switch")).show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.label(SWITCH_QUESTION);
                ui.horizontal(|ui| {
                    let yes = ui.button("Yes").clicked().then_some(true);
                    yes.or_else(|| ui.button("No").clicked().then_some(false))
                })
                .inner
            });
            match answer.inner {
                Some(true) => {
                    self.switch_to = None;
                    self.options.selected_preset = name;
                    return Some(self.confirm());
                }
                Some(false) => self.switch_to = None,
                None => {}
            }
        }
        if let Some(window) = &mut self.save {
            match window.show(ctx, data) {
                Some(SaveOutcome::Enabled(set)) => {
                    self.options.enabled = *set;
                    self.save_directory = window.directory().map(str::to_string);
                    self.save = None;
                }
                Some(SaveOutcome::Failed(text)) => {
                    self.notice = Some(text);
                    self.save = None;
                }
                Some(SaveOutcome::Cancelled) => self.save = None,
                None => {}
            }
        }
        if let Some(window) = &mut self.compare
            && window.show(ctx)
        {
            self.compare = None;
        }
        if let Some(text) = &self.notice {
            let ok = egui::Modal::new(egui::Id::unique("settings-notice")).show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.label(text);
                ui.button("OK").clicked()
            });
            if ok.inner || ok.should_close() {
                self.notice = None;
            }
        }
        None
    }

    fn subwindow_open(&self) -> bool {
        self.import.is_some()
            || self.save.is_some()
            || self.compare.is_some()
            || self.switch_to.is_some()
            || self.notice.is_some()
    }

    pub fn show(&mut self, ctx: &egui::Context, data: &DataCache, textures: &mut IconTextures) -> Option<Outcome> {
        if let Some(outcome) = self.show_subwindows(ctx, data) {
            return Some(outcome);
        }
        if let Some(selection) = &mut self.science {
            match science::show(ctx, data, selection, textures) {
                Some(ScienceOutcome::Confirm(set)) => {
                    self.options.enabled = set;
                    self.science = None;
                }
                Some(ScienceOutcome::Cancel) => self.science = None,
                None => {}
            }
        }
        let science_open = self.science.is_some() || self.subwindow_open();
        let response = egui::Modal::new(egui::Id::unique("settings")).show(ctx, |ui| {
            ui.set_min_size(SIZE);
            ui.set_max_size(SIZE);
            ui.horizontal(|ui| {
                for (tab, name) in TABS {
                    ui.selectable_value(&mut self.tab, tab, name);
                }
            });
            ui.separator();
            let body = SIZE.y - 90.0;
            let mut outcome = None;
            ui.allocate_ui(egui::vec2(SIZE.x, body), |ui| {
                ui.set_min_height(body);
                self.show_tab(ui, ctx, data, textures, &mut outcome);
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Confirm").clicked() {
                    outcome = Some(Outcome::Confirm(Box::new(self.options.clone())));
                }
                if ui.button("Cancel").clicked() {
                    outcome = Some(Outcome::Cancel);
                }
            });
            outcome
        });
        let cancelled = (response.should_close() && !science_open).then_some(Outcome::Cancel);
        response.inner.or(cancelled)
    }

    fn show_tab(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        data: &DataCache,
        textures: &mut IconTextures,
        outcome: &mut Option<Outcome>,
    ) {
        match self.tab {
            Tab::Presets => match self.presets.show(ui) {
                Some(PresetsAction::Use(name)) => {
                    self.options.selected_preset = name;
                    *outcome = Some(self.confirm());
                }
                Some(PresetsAction::Import) => {
                    self.import = Some(ImportWindow::new(self.env.clone(), &self.env.presets()));
                }
                Some(PresetsAction::Compare) => self.compare = CompareWindow::open(self.env.presets()),
                None => {}
            },
            Tab::EnabledObjects => {
                let set = &mut self.options.enabled;
                let action = self.enabled.show(ui, ctx, data, set, textures);
                match action {
                    Some(EnabledAction::SciencePacks) => self.science = Some(SciencePackSelection::default()),
                    Some(EnabledAction::LoadFromSave) => self.save = SaveReadWindow::start(&self.env, ctx),
                    None => {}
                }
            }
            Tab::GraphOptions => graph_tab::show(ui, &mut self.options),
            Tab::Map => map_tab::show(ui, &mut self.options),
        }
    }
}
