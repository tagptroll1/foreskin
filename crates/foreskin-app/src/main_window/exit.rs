//! What has to be asked before an action throws unsaved work away.

use super::Action;
use crate::document::SavePrompt;

/// The next question before `action`, `None` to go ahead. `graph` is what the document asks,
/// `answered` the question just answered with anything but Cancel.
pub(super) fn next_prompt(
    graph: Option<SavePrompt>,
    template_unsaved: bool,
    action: Action,
    answered: Option<SavePrompt>,
) -> Option<SavePrompt> {
    match answered {
        None if action.discards_graph() && graph.is_some() => graph,
        Some(SavePrompt::Template) => None,
        // Only exiting loses the template: New and Load leave its editor alone.
        _ => (action.exits() && template_unsaved).then_some(SavePrompt::Template),
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui;

    use super::super::MainWindow;
    use super::*;
    use crate::document::Answer;
    use crate::paths::{AppPaths, UserPaths};
    use crate::settings::store::SettingsStore;

    const EXITING: [Action; 3] = [Action::Quit, Action::Restart, Action::RunInstaller];
    const GRAPH: [SavePrompt; 2] = [SavePrompt::Discard, SavePrompt::Modified];

    #[test]
    fn only_quit_restart_and_the_installer_exit() {
        for action in EXITING {
            assert!(action.exits());
        }
        for action in [Action::New, Action::Load, Action::Save, Action::Help] {
            assert!(!action.exits());
        }
    }

    #[test]
    fn exiting_asks_about_an_unsaved_template() {
        for action in EXITING {
            let prompt = next_prompt(None, true, action, None);
            assert_eq!(prompt, Some(SavePrompt::Template));
            assert_eq!(next_prompt(None, true, action, prompt), None);
        }
    }

    #[test]
    fn the_graph_is_asked_about_before_the_template() {
        for action in EXITING {
            for graph in GRAPH {
                assert_eq!(next_prompt(Some(graph), true, action, None), Some(graph));
                // Still unsaved after "No", but not asked about again.
                let next = next_prompt(Some(graph), true, action, Some(graph));
                assert_eq!(next, Some(SavePrompt::Template));
                assert_eq!(next_prompt(Some(graph), true, action, next), None);
                assert_eq!(next_prompt(Some(graph), false, action, Some(graph)), None);
            }
        }
    }

    #[test]
    fn new_and_load_never_ask_about_the_template() {
        for action in [Action::New, Action::Load] {
            assert_eq!(next_prompt(None, true, action, None), None);
            for graph in GRAPH {
                assert_eq!(next_prompt(Some(graph), true, action, None), Some(graph));
                assert_eq!(next_prompt(Some(graph), true, action, Some(graph)), None);
            }
        }
    }

    #[test]
    fn nothing_unsaved_asks_nothing() {
        for action in EXITING {
            assert_eq!(next_prompt(None, false, action, None), None);
        }
    }

    /// A window with no document, which never looks for updates.
    fn window(ctx: &egui::Context, dir: &std::path::Path) -> MainWindow {
        let paths = AppPaths {
            assets: dir.join("assets"),
            user: UserPaths::new(&dir.join("config"), &dir.join("data")),
        };
        let mut settings = SettingsStore::load(paths.user.settings.clone());
        settings.update(|s| s.check_for_updates = false);
        MainWindow::new(ctx, paths, settings)
    }

    /// One frame in which the window's X was clicked; whether the close was cancelled.
    fn close_cancelled(ctx: &egui::Context, window: &mut MainWindow) -> bool {
        let viewport = egui::ViewportInfo {
            events: vec![egui::ViewportEvent::Close],
            ..Default::default()
        };
        let input = egui::RawInput {
            viewports: std::iter::once((egui::ViewportId::ROOT, viewport)).collect(),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |_| window.handle_close(ctx));
        // There is no painter to hand the font textures to.
        output.textures_delta.clear();
        output.viewport_output[&egui::ViewportId::ROOT]
            .commands
            .contains(&egui::ViewportCommand::CancelClose)
    }

    const ASKED: Option<(SavePrompt, Action)> = Some((SavePrompt::Template, Action::Quit));

    #[test]
    fn closing_the_window_asks_about_an_unsaved_template() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut window = window(&ctx, dir.path());

        assert!(!close_cancelled(&ctx, &mut window));
        assert_eq!(window.confirm, None);

        window.map.view.open_unsaved_template();
        assert!(window.document.is_none());
        assert!(close_cancelled(&ctx, &mut window));
        assert_eq!(window.confirm, ASKED);
    }

    #[test]
    fn quit_waits_for_the_answer_about_the_template() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let mut window = window(&ctx, dir.path());
        window.map.view.open_unsaved_template();

        window.request(&ctx, Action::Quit);
        assert_eq!(window.confirm, ASKED);
        assert!(!window.closing);

        window.answer(&ctx, Answer::Cancel);
        assert_eq!(window.confirm, None);
        assert!(!window.closing);

        window.request(&ctx, Action::Quit);
        window.answer(&ctx, Answer::Ok);
        assert_eq!(window.confirm, None);
        assert!(window.closing);
    }
}
