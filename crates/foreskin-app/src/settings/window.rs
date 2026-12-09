//! The settings window (`SettingsForm`): tabs for presets, enabled objects and graph options.

use eframe::egui;
use foreskin_data::enabled::SciencePackSelection;
use foreskin_data::load::Preset;
use foreskin_data::model::DataCache;
use foreskin_graph::graph::Graph;

use super::enabled_tab::{EnabledAction, EnabledState};
use super::graph_tab;
use super::options::SettingsOptions;
use super::presets_tab::{PresetsAction, PresetsState};
use super::science::{self, ScienceOutcome};
use super::store::Settings;
use crate::icons::IconTextures;

const SIZE: egui::Vec2 = egui::vec2(780.0, 600.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Presets,
    EnabledObjects,
    GraphOptions,
}

const TABS: [(Tab, &str); 3] = [
    (Tab::Presets, "Presets"),
    (Tab::EnabledObjects, "Enabled Objects"),
    (Tab::GraphOptions, "Graph Options"),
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
}

impl SettingsWindow {
    /// Opens with the values the app has now; `presets` are the valid ones.
    pub fn open(settings: &Settings, graph: &Graph, data: &DataCache, presets: Vec<Preset>) -> Self {
        let mut options = SettingsOptions::current(settings, graph, data);
        options.clamp();
        Self {
            presets: PresetsState::new(presets, &settings.current_preset_name),
            options,
            tab: Tab::Presets,
            enabled: EnabledState::new(),
            science: None,
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, data: &DataCache, textures: &mut IconTextures) -> Option<Outcome> {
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
        let science_open = self.science.is_some();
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
            Tab::Presets => {
                if let Some(PresetsAction::Use(name)) = self.presets.show(ui) {
                    self.options.selected_preset = name;
                    *outcome = Some(Outcome::Confirm(Box::new(self.options.clone())));
                }
            }
            Tab::EnabledObjects => {
                let set = &mut self.options.enabled;
                let action = self.enabled.show(ui, ctx, data, set, textures);
                if let Some(EnabledAction::SciencePacks) = action {
                    self.science = Some(SciencePackSelection::default());
                }
            }
            Tab::GraphOptions => graph_tab::show(ui, &mut self.options),
        }
    }
}
