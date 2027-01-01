//! The modal windows: preset load progress, the unsaved changes and overwrite prompts and
//! messages.

use eframe::egui;
use foreskin_data::import::name::OVERWRITE_TITLE;

use super::{Action, MainWindow};
use crate::document::{Answer, SavePrompt};
use crate::messages;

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
            let (text, buttons): (_, &[(&str, Answer)]) = match prompt {
                SavePrompt::Discard => (messages::UNSAVED, &[("OK", Answer::Ok), ("Cancel", Answer::Cancel)]),
                SavePrompt::Modified => (
                    messages::MODIFIED,
                    &[("Yes", Answer::Yes), ("No", Answer::No), ("Cancel", Answer::Cancel)],
                ),
            };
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
        } else if let Some(target) = &self.overwrite {
            let name = target.file_name().unwrap_or_default().to_string_lossy();
            let text = messages::overwrite(&name);
            // Closing it otherwise writes nothing.
            if let Some(replace) = yes_no(ctx, "overwrite", OVERWRITE_TITLE, &text, false) {
                self.answer_overwrite(replace);
            }
        } else if let Some(question) = &self.map.question {
            // Closing it otherwise keeps the plan: nothing is lost.
            if let Some(keep) = yes_no(ctx, "plan-save", "", &question.text(), true) {
                self.answer_save_question(keep);
            }
        }
    }

    fn answer_overwrite(&mut self, replace: bool) {
        if let Some(target) = self.overwrite.take()
            && replace
        {
            self.save_to(target);
        }
    }
}

/// A Yes/No question; `dismissed` is the answer when it is closed without either button.
fn yes_no(ctx: &egui::Context, id: &str, title: &str, text: &str, dismissed: bool) -> Option<bool> {
    let response = egui::Modal::new(egui::Id::unique(id)).show(ctx, |ui| {
        ui.set_max_width(420.0);
        if !title.is_empty() {
            ui.strong(title);
        }
        ui.label(text);
        ui.horizontal(|ui| {
            let yes = ui.button("Yes").clicked().then_some(true);
            let no = ui.button("No").clicked().then_some(false);
            yes.or(no)
        })
        .inner
    });
    response.inner.or(response.should_close().then_some(dismissed))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, Shape, vec2};
    use foreskin_data::load::{LoadOptions, Preset, load_preset};

    use super::*;
    use crate::document::Document;
    use crate::paths::{AppPaths, UserPaths};
    use crate::settings::store::SettingsStore;

    /// A window with an unsaved graph, its files in `dir`.
    fn window(ctx: &egui::Context, dir: &Path) -> MainWindow {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let mut settings = SettingsStore::load(dir.join("settings.json"));
        settings.update(|s| s.check_for_updates = false);
        let options = LoadOptions {
            load_icons: false,
            filter_recipes: true,
        };
        let preset = Preset::new("Factorio 2.0 Vanilla", assets.join("presets"));
        let data = load_preset(&preset, options, |_, _| {}).unwrap();
        let document = Document::new(data, settings.get(), false);
        let user = UserPaths::new(dir, dir);
        let mut window = MainWindow::new(ctx, AppPaths { assets, user }, settings);
        window.document = Some(document);
        window
    }

    /// Draws one frame of the modals and returns the texts with their places.
    fn frame(ctx: &egui::Context, window: &mut MainWindow, events: Vec<Event>) -> Vec<(String, Pos2)> {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0))),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| window.show_modals(ui.ctx()));
        // There is no painter to hand the font textures to.
        output.textures_delta.clear();
        let texts = output.shapes.iter().filter_map(|clipped| match &clipped.shape {
            Shape::Text(text) => Some((text.galley.text().to_string(), text.visual_bounding_rect().center())),
            _ => None,
        });
        texts.collect()
    }

    fn click(pos: Pos2) -> Vec<Event> {
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        vec![Event::PointerMoved(pos), button(true), button(false)]
    }

    #[test]
    fn save_as_asks_before_replacing_a_file_it_completed_the_name_of() {
        #[derive(Debug)]
        enum Reply {
            Button(&'static str),
            Escape,
            Outside,
        }
        for reply in [Reply::Button("Yes"), Reply::Button("No"), Reply::Escape, Reply::Outside] {
            let dir = tempfile::tempdir().unwrap();
            let target = dir.path().join("base.fjson");
            fs::write(&target, "other graph").unwrap();
            let ctx = egui::Context::default();
            let mut window = window(&ctx, dir.path());

            window.save_chosen(dir.path().join("base"));
            assert!(window.blocked());
            assert_eq!(fs::read_to_string(&target).unwrap(), "other graph");

            // The first frames only measure the modal.
            frame(&ctx, &mut window, Vec::new());
            let texts = frame(&ctx, &mut window, Vec::new());
            let place = |wanted: &str| texts.iter().find(|(text, _)| text == wanted).map(|(_, pos)| *pos);
            assert!(place(OVERWRITE_TITLE).is_some(), "{texts:?}");
            assert!(place(&messages::overwrite("base.fjson")).is_some(), "{texts:?}");

            let events = match reply {
                Reply::Button(label) => click(place(label).unwrap()),
                Reply::Escape => vec![Event::Key {
                    key: Key::Escape,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }],
                Reply::Outside => click(Pos2::new(5.0, 5.0)),
            };
            frame(&ctx, &mut window, events);

            assert!(!window.blocked(), "{reply:?}");
            let replaced = matches!(reply, Reply::Button("Yes"));
            let written = fs::read_to_string(&target).unwrap() != "other graph";
            assert_eq!(written, replaced, "{reply:?}");
            let saved_to = window.document.as_ref().and_then(Document::path);
            assert_eq!(saved_to, replaced.then_some(target.as_path()), "{reply:?}");
        }
    }

    #[test]
    fn save_as_writes_at_once_when_nothing_else_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("base.fjson");
        let ctx = egui::Context::default();
        let mut window = window(&ctx, dir.path());

        // A new file, then the same one as the dialog returns it after confirming.
        for chosen in [dir.path().join("base"), target.clone()] {
            window.save_chosen(chosen);
            assert!(!window.blocked());
            assert_eq!(
                window.document.as_ref().and_then(Document::path),
                Some(target.as_path())
            );
        }
    }
}
