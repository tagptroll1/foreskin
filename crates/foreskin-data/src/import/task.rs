//! Imports and save reads on their own thread, reporting over a channel the UI polls.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use super::preset::{ImportObserver, ImportRequest, import_preset};
use super::savefile::{SaveReadContext, SaveReadError, read_enabled_with};
use super::{CancelToken, FactorioRunner, ImportError, MissingIcons};
use crate::load::Preset;
use crate::model::SaveFileInfo;

#[derive(Debug)]
pub enum ImportEvent {
    /// A percentage, and a status text unless it is unchanged (empty).
    Progress { percent: i32, status: String },
    /// Ask [`MissingIcons::message`] and send the answer; dropping the sender means no.
    ConfirmMissingIcons { missing: MissingIcons, reply: Sender<bool> },
    /// The last event.
    Finished(Result<Preset, ImportError>),
}

/// A running background job. Dropping it cancels the job.
#[derive(Debug)]
pub struct Task<T> {
    pub events: Receiver<T>,
    cancel: CancelToken,
}

impl<T> Task<T> {
    /// Kills Factorio, or stops the icon processing; the job then cleans up and finishes.
    pub fn cancel(&self) {
        self.cancel.cancel();
    }
}

impl<T> Drop for Task<T> {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

fn spawn<T: Send + 'static>(job: impl FnOnce(Sender<T>, CancelToken) + Send + 'static) -> Task<T> {
    let (sender, events) = mpsc::channel();
    let cancel = CancelToken::new();
    let token = cancel.clone();
    thread::spawn(move || job(sender, token));
    Task { events, cancel }
}

struct ChannelObserver(Sender<ImportEvent>);

// A closed channel means the task was dropped, which also cancels it.
impl ImportObserver for ChannelObserver {
    fn progress(&mut self, percent: i32, status: &str) {
        let status = status.to_string();
        let _ = self.0.send(ImportEvent::Progress { percent, status });
    }

    fn confirm_missing_icons(&mut self, missing: MissingIcons) -> bool {
        let (reply, answer) = mpsc::channel();
        let sent = self.0.send(ImportEvent::ConfirmMissingIcons { missing, reply });
        sent.is_ok() && answer.recv().unwrap_or(false)
    }
}

/// Starts [`import_preset`] on a new thread.
pub fn spawn_import(request: ImportRequest, runner: impl FactorioRunner + Send + 'static) -> Task<ImportEvent> {
    spawn(move |sender, cancel| {
        let mut observer = ChannelObserver(sender.clone());
        let result = import_preset(&request, &runner, &cancel, &mut observer);
        let _ = sender.send(ImportEvent::Finished(result));
    })
}

/// Starts a save read on a new thread; the one event is its result.
pub fn spawn_save_read(
    save: PathBuf,
    context: SaveReadContext,
    runner: impl FactorioRunner + Send + 'static,
) -> Task<Result<SaveFileInfo, SaveReadError>> {
    spawn(move |sender, cancel| {
        let _ = sender.send(read_enabled_with(&save, &context, &runner, &cancel));
    })
}
