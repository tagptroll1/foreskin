//! Loading a map on a background thread, as presets are in `loading`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;
use std::time::{Duration, Instant};

use foreskin_data::import::savefile::SaveReadContext;
use foreskin_data::import::{CancelToken, ProcessRunner};
use foreskin_map::load::{LoadProgress, MapRequest, load_cached_with_sprites, load_map};
use foreskin_map::snapshot::MapSnapshot;
use foreskin_map::sprites::SpriteSet;

/// A map and the sprites of its mods.
pub struct LoadedMap {
    pub save: PathBuf,
    pub snapshot: MapSnapshot,
    pub sprites: SpriteSet,
}

/// The map, or the message to show; `Ok(None)` after a cancel, or if only the cache was to be
/// used and has no current map.
pub type LoadResult = Result<Option<Box<LoadedMap>>, String>;

/// Where a load reads and caches.
#[derive(Debug, Clone)]
pub struct LoadEnv {
    pub context: SaveReadContext,
    /// The app's data directory.
    pub data_dir: PathBuf,
    /// Never run Factorio.
    pub cached_only: bool,
}

pub struct LoadJob {
    events: Receiver<LoadResult>,
    updates: Receiver<LoadProgress>,
    latest: Option<LoadProgress>,
    started: Instant,
    cancel: CancelToken,
}

fn run(
    save: PathBuf,
    refresh: bool,
    env: &LoadEnv,
    cancel: &CancelToken,
    progress: &dyn Fn(LoadProgress),
) -> LoadResult {
    let request = MapRequest {
        save: &save,
        data_dir: &env.data_dir,
        refresh,
    };
    let loaded = if env.cached_only {
        let Some(loaded) = load_cached_with_sprites(&env.data_dir, &save, progress) else {
            return Ok(None);
        };
        Ok(loaded)
    } else {
        load_map(request, &env.context, &ProcessRunner, cancel, progress)
    };
    match loaded {
        Ok((snapshot, sprites)) => Ok(Some(Box::new(LoadedMap {
            save,
            snapshot,
            sprites,
        }))),
        Err(error) => error.user_message().map_or(Ok(None), Err),
    }
}

impl LoadJob {
    /// Starts loading `save`; `wake` is called on every progress update and when
    /// [`poll`](Self::poll) has the result.
    pub fn start(save: &Path, refresh: bool, env: LoadEnv, wake: impl Fn() + Send + Sync + 'static) -> Self {
        let (sender, events) = channel();
        let (progress_sender, updates) = channel();
        let cancel = CancelToken::new();
        let (save, token) = (save.to_path_buf(), cancel.clone());
        let wake = Arc::new(wake);
        thread::spawn(move || {
            let on_progress = {
                let wake = Arc::clone(&wake);
                move |update: LoadProgress| {
                    // A send only fails when nobody wants the result anymore.
                    let _ = progress_sender.send(update);
                    wake();
                }
            };
            let _ = sender.send(run(save, refresh, &env, &token, &on_progress));
            wake();
        });
        Self {
            events,
            updates,
            latest: None,
            started: Instant::now(),
            cancel,
        }
    }

    pub fn cancel(&self) {
        self.cancel.cancel();
    }

    /// The latest stage reported, if any.
    pub fn progress(&mut self) -> Option<&LoadProgress> {
        while let Ok(update) = self.updates.try_recv() {
            self.latest = Some(update);
        }
        self.latest.as_ref()
    }

    pub fn elapsed(&self) -> Duration {
        self.started.elapsed()
    }

    /// The result once the load has ended.
    pub fn poll(&mut self) -> Option<LoadResult> {
        match self.events.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("The map loader crashed.".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use foreskin_data::import::SystemPaths;
    use foreskin_map::load::LoadStage;

    use super::*;

    #[test]
    fn progress_keeps_the_latest_update_and_wakes_for_each() {
        let dir = std::env::temp_dir().join("foreskin-job-progress");
        let env = LoadEnv {
            context: SaveReadContext {
                system: SystemPaths::linux(Some(dir.join("home"))),
                assets_dir: dir.join("assets"),
                work_dir: dir.join("work"),
            },
            data_dir: dir.join("data"),
            cached_only: true,
        };
        let wakes = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&wakes);
        // The save does not exist, so only the cache read is reported.
        let mut job = LoadJob::start(&dir.join("none.zip"), false, env, move || {
            counter.fetch_add(1, Ordering::SeqCst);
        });
        let result = loop {
            if let Some(result) = job.poll() {
                break result;
            }
            thread::yield_now();
        };
        assert!(matches!(result, Ok(None)));
        let latest = job.progress().copied().unwrap();
        assert_eq!(latest.stage, LoadStage::ReadingMapCache);
        assert_eq!(latest.fraction, None);
        // The stage woke before the result was sent; the wake for the result may come later.
        assert!(wakes.load(Ordering::SeqCst) >= 1);
    }
}
