//! Opening a graph saved with another preset: compare the presets, then use the matching one or
//! ask (`ProductionGraphViewer.ResolveChosenPresetAsync`).

use eframe::egui;

use super::{MainWindow, Pending};
use crate::messages::Message;
use crate::presets::select::{Comparison, Resolution, SelectOutcome, SelectWindow, switched_message};

impl MainWindow {
    /// Compares the presets with the graph before it is loaded; other loads go straight on.
    pub(super) fn start_comparison(&mut self, ctx: &egui::Context, pending: Pending) {
        let Pending::Open(_, saved) = &pending else {
            self.start_load(ctx, pending);
            return;
        };
        let wake = ctx.clone();
        let saved = (**saved).clone();
        let comparison = Comparison::start(self.paths.presets(), saved, move || wake.request_repaint());
        self.comparison = Some((comparison, pending));
    }

    pub(super) fn poll_comparison(&mut self, ctx: &egui::Context) {
        let Some((comparison, _)) = &mut self.comparison else {
            return;
        };
        let Some(resolution) = comparison.poll() else {
            return;
        };
        let Some((_, pending)) = self.comparison.take() else {
            return;
        };
        match resolution {
            Resolution::Use(preset) => {
                let previous = self.settings.get().current_preset_name.clone();
                if previous != preset.name {
                    let text = switched_message(&previous, &preset.name);
                    self.messages.push_back(Message::new(text));
                    self.settings.update(|s| s.current_preset_name = preset.name);
                }
                self.start_load(ctx, pending);
            }
            Resolution::Choose(errors) => self.selection = Some((SelectWindow::new(errors), pending)),
            // The load reports the missing default preset.
            Resolution::NoPresets => self.start_load(ctx, pending),
        }
    }

    pub(super) fn show_preset_choice(&mut self, ctx: &egui::Context) {
        if self.comparison.is_some() && self.messages.is_empty() {
            egui::Modal::new(egui::Id::unique("preset-compare")).show(ctx, |ui| {
                ui.set_width(300.0);
                ui.label("Comparing presets with the graph...");
                ui.add(egui::ProgressBar::new(0.0).animate(true));
            });
        }
        let Some((window, _)) = &mut self.selection else {
            return;
        };
        let Some(outcome) = window.show(ctx) else {
            return;
        };
        let Some((_, pending)) = self.selection.take() else {
            return;
        };
        if let SelectOutcome::Chosen(name) = outcome {
            self.settings.update(|s| s.current_preset_name = name);
            self.start_load(ctx, pending);
        }
    }
}
