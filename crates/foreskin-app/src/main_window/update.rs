//! Looking for a newer release (startup and the top bar button) and the "Update available"
//! window, with "Update now". The check and the installing are `foreskin-update`'s.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use eframe::egui;
use foreskin_update::{Error, InstallKind, Plan, Release, Version};

use super::{Action, MainWindow};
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

/// Where "Update now" is. What the window shows follows from it.
#[derive(Debug, Clone, Default)]
enum Install {
    #[default]
    Idle,
    Downloading {
        asset: String,
        done: u64,
        total: u64,
    },
    Installing,
    /// Folder kinds: the new files are in place, the old program still runs.
    Installed,
    /// Installer kind: the setup is downloaded and checked, waiting to be started.
    Ready,
    /// The text for the window.
    Failed(String),
}

/// Sent by the thread that downloads and installs.
enum Event {
    Progress(u64, u64),
    Installing,
    Done,
    Failed(Error),
}

struct Worker {
    events: Receiver<Event>,
    cancel: Arc<AtomicBool>,
    plan: Plan,
}

/// The buttons of the update window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Click {
    Start,
    Cancel,
    Restart,
    Install,
    Later,
    OpenPage,
    Close,
}

impl Click {
    fn label(self) -> &'static str {
        match self {
            Self::Start => "Update now",
            Self::Cancel => "Cancel",
            Self::Restart => "Restart",
            Self::Install => "Install",
            Self::Later => "Later",
            Self::OpenPage => "Open release page",
            Self::Close => "Close",
        }
    }
}

/// What the update window says and offers.
#[derive(Debug, PartialEq, Eq)]
struct Content {
    text: String,
    buttons: Vec<Click>,
}

/// `available` is the "Foreskin v0.8 is available" text. "Update now" is only offered for
/// installs that can update themselves: Nix and dev builds get the plain notice.
fn content(install: &Install, available: &str, tag: &str, can_update: bool) -> Content {
    let (text, buttons) = match install {
        Install::Idle => {
            let update = can_update.then_some(Click::Start);
            let buttons = update.into_iter().chain([Click::OpenPage, Click::Close]);
            (available.to_owned(), buttons.collect())
        }
        Install::Downloading { asset, done, total } => {
            let percent = if *total == 0 { 0 } else { (done * 100 / total).min(100) };
            (format!("Downloading {asset}... {percent}%"), vec![Click::Cancel])
        }
        Install::Installing => ("Installing...".to_owned(), vec![]),
        Install::Installed => (
            format!("Foreskin {tag} is installed. Restart now?"),
            vec![Click::Restart, Click::Later],
        ),
        Install::Ready => (
            format!("Foreskin {tag} is downloaded. Install it now? Foreskin closes and starts again."),
            vec![Click::Install, Click::Later],
        ),
        Install::Failed(text) => (text.clone(), vec![Click::OpenPage, Click::Close]),
    };
    Content { text, buttons }
}

fn failed_text(error: &Error) -> String {
    format!("Update failed: {error}. See log for more details")
}

/// The state of the update check; empty until a check finds something.
#[derive(Default)]
pub(super) struct Updates {
    running: Option<Running>,
    /// Kept until the app closes.
    available: Option<Release>,
    window_open: bool,
    /// How this copy is installed and where its exe is; `None` if unknown.
    kind: Option<(InstallKind, PathBuf)>,
    install: Install,
    worker: Option<Worker>,
    /// The finished update, for the restart or the setup.
    plan: Option<Plan>,
}

impl Updates {
    /// Finds out how Foreskin is installed and removes what an earlier update left behind.
    pub(super) fn detect_install(&mut self) {
        self.kind = foreskin_update::detect_current();
        if let Some((kind, exe)) = &self.kind {
            for failure in foreskin_update::clean_leftovers(*kind, exe) {
                log::warn!("Could not remove update leftover {failure}");
            }
        }
    }

    fn can_update(&self) -> bool {
        self.kind.as_ref().is_some_and(|(kind, _)| kind.can_update())
    }

    /// "Update now": downloads, checks and (folder kinds) installs in a background thread.
    fn start_install(&mut self, ctx: &egui::Context) {
        let (Some(release), Some((kind, exe))) = (&self.available, &self.kind) else {
            return;
        };
        let plan = match Plan::new(*kind, release, exe) {
            Ok(plan) => plan,
            Err(error) => {
                log::warn!("Cannot update: {error}");
                self.install = Install::Failed(failed_text(&error));
                return;
            }
        };
        let (sender, events) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.install = Install::Downloading {
            asset: plan.asset.name.clone(),
            done: 0,
            total: plan.asset.size,
        };
        self.worker = Some(Worker {
            events,
            cancel: cancel.clone(),
            plan: plan.clone(),
        });
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            // The receiver is gone when the app closes.
            let send = |event| {
                let _ = sender.send(event);
                ctx.request_repaint();
            };
            let mut progress = |done: u64, total: u64| send(Event::Progress(done, total));
            let mut result = plan.download(&cancel, &mut progress);
            if result.is_ok() && plan.kind.is_folder() {
                send(Event::Installing);
                result = plan.install();
            }
            send(result.map_or_else(Event::Failed, |()| Event::Done));
        });
    }

    fn cancel(&self) {
        if let Some(worker) = &self.worker {
            worker.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Takes the events of the install thread in. True when the setup is ready to start.
    fn poll_install(&mut self) -> bool {
        let Some(worker) = &self.worker else {
            return false;
        };
        let mut gone = false;
        let events: Vec<Event> = std::iter::from_fn(|| match worker.events.try_recv() {
            Ok(event) => Some(event),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                gone = true;
                None
            }
        })
        .collect();
        let plan = worker.plan.clone();
        let mut finished = false;
        let mut ready = false;
        for event in events {
            match event {
                Event::Progress(now, all) => {
                    if let Install::Downloading { done, total, .. } = &mut self.install {
                        (*done, *total) = (now, all);
                    }
                }
                Event::Installing => self.install = Install::Installing,
                Event::Done => {
                    ready = !plan.kind.is_folder();
                    self.install = if ready { Install::Ready } else { Install::Installed };
                    self.plan = Some(plan.clone());
                }
                // Cancelling is not a failure.
                Event::Failed(Error::Cancelled) => self.install = Install::Idle,
                Event::Failed(error) => {
                    log::warn!("Update failed: {error}");
                    self.install = Install::Failed(failed_text(&error));
                }
            }
            finished |= !matches!(self.install, Install::Downloading { .. } | Install::Installing);
        }
        if finished || gone {
            if !finished {
                let error = Error::Network("the update stopped unexpectedly".into());
                self.install = Install::Failed(failed_text(&error));
            }
            self.worker = None;
        }
        ready
    }

    /// Starts the new version: the installed program (`restart`) or the downloaded setup.
    /// False when that failed (logged).
    pub(super) fn start_new_version(&mut self, restart: bool) -> bool {
        let result = match (&self.install, &self.plan) {
            (Install::Installed, Some(plan)) if restart => plan.restart(),
            (Install::Ready, Some(plan)) if !restart => plan.launch_installer(),
            _ => Err(Error::Unsupported),
        };
        if let Err(error) = &result {
            log::warn!("Could not start the new version: {error}");
        }
        result.is_ok()
    }

    /// "Later" after an install: the new version runs at the next start.
    fn later(&mut self) {
        match std::mem::take(&mut self.install) {
            Install::Installed => self.available = None,
            Install::Ready => {
                if let Some(plan) = self.plan.take() {
                    plan.discard();
                }
            }
            other => self.install = other,
        }
        self.window_open = false;
    }

    fn close_window(&mut self) {
        if matches!(self.install, Install::Failed(_)) {
            self.install = Install::Idle;
        }
        self.window_open = false;
    }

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
        let url = release.html_url.clone();
        let available = available_text(&release.tag, current_version());
        let content = content(
            &self.updates.install,
            &available,
            &release.tag,
            self.updates.can_update(),
        );
        // Escape must not hide the window while a download or install is under way.
        let busy = matches!(self.updates.install, Install::Downloading { .. } | Install::Installing);
        let response = egui::Modal::new(egui::Id::unique("update-available")).show(ctx, |ui| {
            ui.set_max_width(420.0);
            ui.strong("Update available");
            ui.label(&content.text);
            ui.horizontal(|ui| {
                let mut clicked = None;
                for button in &content.buttons {
                    if ui.button(button.label()).clicked() {
                        clicked = Some(*button);
                    }
                }
                clicked
            })
            .inner
        });
        let click = response
            .inner
            .or_else(|| (response.should_close() && !busy).then_some(Click::Close));
        let Some(click) = click else {
            return;
        };
        match click {
            Click::Start => self.updates.start_install(ctx),
            Click::Cancel => self.updates.cancel(),
            Click::Later => self.updates.later(),
            Click::Close => self.updates.close_window(),
            Click::OpenPage => {
                ctx.open_url(egui::OpenUrl::new_tab(&url));
                self.updates.close_window();
            }
            // Hidden so that the unsaved-graph prompt is not behind this window; the arrow
            // opens it again if the prompt is answered with "no".
            Click::Restart => {
                self.updates.window_open = false;
                self.request(ctx, Action::Restart);
            }
            Click::Install => {
                self.updates.window_open = false;
                self.request(ctx, Action::RunInstaller);
            }
        }
    }

    /// Takes the progress of "Update now" in. A verified setup is started right away, after
    /// the same unsaved-graph prompt as Quit.
    pub(super) fn poll_install(&mut self, ctx: &egui::Context) {
        if self.updates.poll_install() {
            self.updates.window_open = false;
            self.request(ctx, Action::RunInstaller);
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

    const AVAILABLE: &str = "Foreskin v0.8 is available (you have v0.7)";

    fn shown(install: &Install, can_update: bool) -> Content {
        content(install, AVAILABLE, "v0.8", can_update)
    }

    #[test]
    fn update_now_only_where_the_install_can_update() {
        let with = shown(&Install::Idle, true);
        assert_eq!(with.text, AVAILABLE);
        assert_eq!(with.buttons, [Click::Start, Click::OpenPage, Click::Close]);
        // Nix and dev builds: the notice and nothing else, no hint how to update.
        let without = shown(&Install::Idle, false);
        assert_eq!(without.text, AVAILABLE);
        assert_eq!(without.buttons, [Click::OpenPage, Click::Close]);
        assert_eq!(Click::Start.label(), "Update now");
    }

    #[test]
    fn progress_shows_a_percentage_and_only_cancel() {
        let downloading = Install::Downloading {
            asset: "foreskin-0.8-linux-x86_64.tar.gz".into(),
            done: 250,
            total: 1000,
        };
        let content = shown(&downloading, true);
        assert_eq!(content.text, "Downloading foreskin-0.8-linux-x86_64.tar.gz... 25%");
        assert_eq!(content.buttons, [Click::Cancel]);
        let unknown = Install::Downloading {
            asset: "a".into(),
            done: 5,
            total: 0,
        };
        assert_eq!(shown(&unknown, true).text, "Downloading a... 0%");
        let installing = shown(&Install::Installing, true);
        assert_eq!(
            (installing.text.as_str(), installing.buttons.len()),
            ("Installing...", 0)
        );
    }

    #[test]
    fn after_the_install_the_user_chooses_when_to_restart() {
        let content = shown(&Install::Installed, true);
        assert_eq!(content.text, "Foreskin v0.8 is installed. Restart now?");
        assert_eq!(content.buttons, [Click::Restart, Click::Later]);
        assert_eq!(Click::Restart.label(), "Restart");
        assert_eq!(Click::Later.label(), "Later");
    }

    #[test]
    fn a_failure_offers_the_release_page() {
        let text = failed_text(&Error::ChecksumMismatch("a.zip".into()));
        assert_eq!(
            text,
            "Update failed: the download of a.zip does not match its SHA-256. See log for more details"
        );
        let content = shown(&Install::Failed(text.clone()), true);
        assert_eq!(content.text, text);
        assert_eq!(content.buttons, [Click::OpenPage, Click::Close]);
    }

    #[test]
    fn closing_a_failure_resets_the_window() {
        let mut updates = Updates {
            install: Install::Failed("x".into()),
            window_open: true,
            ..Updates::default()
        };
        updates.close_window();
        assert!(matches!(updates.install, Install::Idle) && !updates.window_open);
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
