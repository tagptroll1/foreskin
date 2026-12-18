//! Looking for a newer release (startup and the top bar button) and the "Update available"
//! window. The check itself is `foreskin-update`'s.

use std::sync::mpsc::{self, Receiver, TryRecvError};

use eframe::egui;
use foreskin_update::{Error, Release, Version};

use super::MainWindow;
use crate::messages::{self, Message};

type CheckResult = Result<Option<Release>, Error>;

/// The version this build is.
fn current_version() -> Version {
    // The workspace version is always a valid one; 0.0 would only ever offer an update.
    Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Version::new(0, 0, 0))
}

/// "Foreskin v0.8 is available (you have v0.7)": the arrow's tooltip and the window's text.
fn available_text(new_tag: &str, current: Version) -> String {
    format!("Foreskin {new_tag} is available (you have {current})")
}

/// What the user is told about a finished check. Only a manual check reports that there is
/// nothing new or that it failed: the startup check stays quiet. A found update is never a
/// message, the arrow shows it.
fn message_for(manual: bool, current: Version, result: &CheckResult) -> Option<Message> {
    match result {
        Ok(Some(_)) => None,
        Ok(None) => manual.then(|| Message::new(messages::up_to_date(current))),
        Err(_) => manual.then(|| Message::new(messages::UPDATE_CHECK_FAILED)),
    }
}

struct Running {
    result: Receiver<CheckResult>,
    manual: bool,
}

/// The state of the update check; empty until a check finds something.
#[derive(Default)]
pub(super) struct Updates {
    running: Option<Running>,
    /// Kept until the app closes.
    available: Option<Release>,
    window_open: bool,
}

impl Updates {
    /// Checks in the background; ignored while a check is running.
    pub(super) fn start(&mut self, ctx: &egui::Context, manual: bool) {
        if self.running.is_some() {
            return;
        }
        let (sender, result) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            // The receiver is gone when the app closes.
            let _ = sender.send(foreskin_update::check(current_version()));
            ctx.request_repaint();
        });
        self.running = Some(Running { result, manual });
    }

    /// Takes a finished check in; the message to show for it, if any.
    pub(super) fn poll(&mut self) -> Option<Message> {
        let running = self.running.as_ref()?;
        let result = match running.result.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err(Error::Network("the check stopped unexpectedly".into())),
        };
        let manual = running.manual;
        self.running = None;
        let message = message_for(manual, current_version(), &result);
        match result {
            Ok(Some(release)) => self.available = Some(release),
            Ok(None) => {}
            Err(error) => log::warn!("Could not check for updates: {error}"),
        }
        message
    }

    /// The tooltip of the arrow; `None` while no newer release is known.
    pub(super) fn arrow_text(&self) -> Option<String> {
        let release = self.available.as_ref()?;
        Some(available_text(&release.tag, current_version()))
    }

    pub(super) fn open_window(&mut self) {
        self.window_open = self.available.is_some();
    }

    pub(super) fn window_is_open(&self) -> bool {
        self.window_open
    }
}

impl MainWindow {
    /// The "Update available" window; closing it keeps the arrow.
    pub(super) fn show_update_window(&mut self, ctx: &egui::Context) {
        let Some(release) = self.updates.available.as_ref().filter(|_| self.updates.window_open) else {
            return;
        };
        let text = available_text(&release.tag, current_version());
        let url = release.html_url.clone();
        let response = egui::Modal::new(egui::Id::unique("update-available")).show(ctx, |ui| {
            ui.set_max_width(420.0);
            ui.strong("Update available");
            ui.label(text);
            ui.horizontal(|ui| {
                if ui.button("Open release page").clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab(&url));
                    return true;
                }
                ui.button("Close").clicked()
            })
            .inner
        });
        if response.inner || response.should_close() {
            self.updates.window_open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str) -> Release {
        let json = format!(r#"{{"tag_name":"{tag}","html_url":"https://example.invalid/{tag}"}}"#);
        Release::parse(&json).unwrap()
    }

    const CURRENT: Version = Version::new(0, 7, 0);

    #[test]
    fn a_found_update_is_never_a_message() {
        let found: CheckResult = Ok(Some(release("v0.8")));
        assert_eq!(message_for(true, CURRENT, &found), None);
        assert_eq!(message_for(false, CURRENT, &found), None);
    }

    #[test]
    fn a_manual_check_reports_nothing_new_and_failure() {
        let none: CheckResult = Ok(None);
        let text = message_for(true, CURRENT, &none).unwrap().text;
        assert_eq!(text, "Foreskin v0.7 is up to date.");
        let failed: CheckResult = Err(Error::Status(500));
        let text = message_for(true, CURRENT, &failed).unwrap().text;
        assert_eq!(text, "Could not check for updates. See log for more details");
    }

    #[test]
    fn the_startup_check_stays_quiet() {
        let failed: CheckResult = Err(Error::Network("down".into()));
        assert_eq!(message_for(false, CURRENT, &failed), None);
        assert_eq!(message_for(false, CURRENT, &Ok(None)), None);
    }

    #[test]
    fn the_arrow_text_names_both_versions() {
        let text = available_text("v0.8", Version::new(0, 7, 1));
        assert_eq!(text, "Foreskin v0.8 is available (you have v0.7.1)");
    }

    #[test]
    fn no_arrow_text_without_a_newer_release() {
        let mut updates = Updates::default();
        assert_eq!(updates.arrow_text(), None);
        updates.open_window();
        assert!(!updates.window_is_open());
        updates.available = Some(release("v99.0"));
        let expected = format!("Foreskin v99.0 is available (you have {})", current_version());
        assert_eq!(updates.arrow_text().unwrap(), expected);
        updates.open_window();
        assert!(updates.window_is_open());
    }
}
