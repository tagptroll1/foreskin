//! The modal windows: preset load progress, the unsaved changes prompt and messages.

use eframe::egui;

use super::{Action, MainWindow};
use crate::document::{Answer, SavePrompt};
use crate::messages;

/// The text and buttons of the "Are you sure?" modal.
pub(super) fn question(prompt: SavePrompt) -> (&'static str, &'static [(&'static str, Answer)]) {
    const OK_CANCEL: &[(&str, Answer)] = &[("OK", Answer::Ok), ("Cancel", Answer::Cancel)];
    match prompt {
        SavePrompt::Template => (messages::UNSAVED_TEMPLATE, OK_CANCEL),
        SavePrompt::Discard => (messages::UNSAVED, OK_CANCEL),
        SavePrompt::Modified => (
            messages::MODIFIED,
            &[("Yes", Answer::Yes), ("No", Answer::No), ("Cancel", Answer::Cancel)],
        ),
    }
}

impl MainWindow {
    pub(super) fn show_modals(&mut self, ctx: &egui::Context) {
        // Messages first: they explain what a following load is doing.
        if let Some(message) = self.messages.front() {
            let response = egui::Modal::new(egui::Id::unique("message")).show(ctx, |ui| {
                ui.set_max_width(420.0);
                if !message.title.is_empty() {
                    ui.strong(&message.title);
                }
                ui.label(&message.text);
                ui.button("OK").clicked()
            });
            if response.inner || response.should_close() {
                self.messages.pop_front();
                if self.fatal && self.messages.is_empty() {
                    self.perform(ctx, Action::Quit);
                }
            }
        } else if let Some((load, _)) = &self.load {
            egui::Modal::new(egui::Id::unique("preset-load")).show(ctx, |ui| {
                ui.set_width(400.0);
                ui.label(format!("Loading preset: {}", load.preset_name()));
                let fraction = load.percent() as f32 / 100.0;
                ui.add(egui::ProgressBar::new(fraction).show_percentage());
                ui.label(load.status());
            });
        } else if let Some((prompt, _)) = self.confirm {
            let (text, buttons) = question(prompt);
            let response = egui::Modal::new(egui::Id::unique("confirm")).show(ctx, |ui| {
                ui.strong(messages::CONFIRM_TITLE);
                ui.label(text);
                ui.horizontal(|ui| {
                    let mut chosen = None;
                    for &(label, answer) in buttons {
                        if ui.button(label).clicked() {
                            chosen = Some(answer);
                        }
                    }
                    chosen
                })
                .inner
            });
            let cancelled = response.should_close().then_some(Answer::Cancel);
            if let Some(answer) = response.inner.or(cancelled) {
                self.answer(ctx, answer);
            }
        } else if let Some(question) = &self.map.question {
            let text = question.text();
            let response = egui::Modal::new(egui::Id::unique("plan-save")).show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.label(text);
                ui.horizontal(|ui| {
                    let yes = ui.button("Yes").clicked().then_some(true);
                    let no = ui.button("No").clicked().then_some(false);
                    yes.or(no)
                })
                .inner
            });
            // Closing it otherwise keeps the plan: nothing is lost.
            let dismissed = response.should_close().then_some(true);
            if let Some(keep) = response.inner.or(dismissed) {
                self.answer_save_question(keep);
            }
        }
    }
}
