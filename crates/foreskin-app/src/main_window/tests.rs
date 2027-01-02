use tempfile::TempDir;

use super::*;
use crate::paths::UserPaths;

const CLOSING: [Action; 3] = [Action::Quit, Action::Restart, Action::RunInstaller];
const DOCUMENT_PROMPTS: [Option<SavePrompt>; 3] = [None, Some(SavePrompt::Discard), Some(SavePrompt::Modified)];

#[test]
fn only_new_load_and_quit_discard_the_graph() {
    for action in [Action::New, Action::Load].into_iter().chain(CLOSING) {
        assert!(action.discards_graph());
    }
    for action in [Action::Save, Action::SaveAs, Action::Import, Action::Help] {
        assert!(!action.discards_graph());
    }
}

#[test]
fn closing_the_app_asks_about_the_template_first() {
    for action in CLOSING {
        for document in DOCUMENT_PROMPTS {
            assert_eq!(next_prompt(action, true, false, document), Some(SavePrompt::Template));
        }
    }
}

#[test]
fn the_graph_is_asked_about_after_the_template() {
    for action in CLOSING {
        for document in DOCUMENT_PROMPTS {
            assert_eq!(next_prompt(action, true, true, document), document);
        }
    }
}

#[test]
fn new_and_load_only_ask_about_the_graph() {
    for action in [Action::New, Action::Load] {
        for document in DOCUMENT_PROMPTS {
            assert_eq!(next_prompt(action, true, false, document), document);
        }
    }
}

/// A window without a document; the directory holds its files.
fn window(ctx: &egui::Context) -> (MainWindow, TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let paths = AppPaths {
        assets: dir.path().into(),
        user: UserPaths::new(dir.path(), dir.path()),
    };
    let mut settings = SettingsStore::load(paths.user.settings.clone());
    settings.update(|s| s.check_for_updates = false);
    (MainWindow::new(ctx, paths, settings), dir)
}

/// One frame with the window's close button pressed; what the window asked of the viewport.
fn close(ctx: &egui::Context, window: &mut MainWindow) -> Vec<egui::ViewportCommand> {
    let mut input = egui::RawInput::default();
    let viewport = input.viewports.entry(egui::ViewportId::ROOT).or_default();
    viewport.events.push(egui::ViewportEvent::Close);
    let mut output = ctx.run_ui(input, |ui| window.handle_close(ui.ctx()));
    output.textures_delta.clear();
    output.viewport_output[&egui::ViewportId::ROOT].commands.clone()
}

fn modals(ctx: &egui::Context, window: &mut MainWindow, events: Vec<egui::Event>) {
    let input = egui::RawInput {
        events,
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| window.show_modals(ui.ctx()));
    output.textures_delta.clear();
}

#[test]
fn closing_the_window_asks_about_the_template_without_a_document() {
    let ctx = egui::Context::default();
    let (mut window, _dir) = window(&ctx);
    window.map.view.open_template_with_changes();

    let commands = close(&ctx, &mut window);
    assert!(commands.contains(&egui::ViewportCommand::CancelClose));
    assert_eq!(window.confirm, Some((SavePrompt::Template, Action::Quit)));

    window.answer(&ctx, Answer::Cancel);
    assert_eq!(window.confirm, None);
    assert!(!window.closing);
    assert!(window.map.view.has_unsaved_template());

    close(&ctx, &mut window);
    window.answer(&ctx, Answer::Ok);
    assert_eq!(window.confirm, None);
    assert!(window.closing);
}

#[test]
fn closing_the_window_without_changes_is_not_stopped() {
    let ctx = egui::Context::default();
    let (mut window, _dir) = window(&ctx);

    let commands = close(&ctx, &mut window);
    assert!(!commands.contains(&egui::ViewportCommand::CancelClose));
    assert_eq!(window.confirm, None);
}

#[test]
fn dismissing_the_template_question_keeps_the_app_running() {
    let ctx = egui::Context::default();
    let (mut window, _dir) = window(&ctx);
    window.map.view.open_template_with_changes();
    close(&ctx, &mut window);

    let (text, buttons) = modals::question(SavePrompt::Template);
    assert_eq!(text, messages::UNSAVED_TEMPLATE);
    assert_eq!(buttons, [("OK", Answer::Ok), ("Cancel", Answer::Cancel)]);

    modals(&ctx, &mut window, Vec::new());
    modals(&ctx, &mut window, Vec::new());
    assert!(window.confirm.is_some());
    let escape = egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    modals(&ctx, &mut window, vec![escape]);
    assert_eq!(window.confirm, None);
    assert!(!window.closing);
    assert!(window.map.view.has_unsaved_template());
}
