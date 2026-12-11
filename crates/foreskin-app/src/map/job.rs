//! Loading a map on a background thread, as presets are in `loading`.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

use foreskin_data::import::savefile::SaveReadContext;
use foreskin_data::import::{CancelToken, ProcessRunner};
use foreskin_map::load::{MapRequest, load_cached, load_map};
use foreskin_map::snapshot::MapSnapshot;
use foreskin_map::sprites::{self, SpriteSet};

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
    cancel: CancelToken,
}

fn run(save: PathBuf, refresh: bool, env: &LoadEnv, cancel: &CancelToken) -> LoadResult {
    let request = MapRequest {
        save: &save,
        data_dir: &env.data_dir,
        refresh,
    };
    let loaded = if env.cached_only {
        let Some(snapshot) = load_cached(&env.data_dir, &save) else {
            return Ok(None);
        };
        Ok(snapshot)
    } else {
        load_map(request, &env.context, &ProcessRunner, cancel)
    };
    match loaded {
        Ok(snapshot) => {
            // Read here too: a large set takes a while.
            let sprites = sprites::cache::load(&env.data_dir, &snapshot.mods).unwrap_or_default();
            Ok(Some(Box::new(LoadedMap {
                save,
                snapshot,
                sprites,
            })))
        }
        Err(error) => error.user_message().map_or(Ok(None), Err),
    }
}

impl LoadJob {
    /// Starts loading `save`; `wake` is called when [`poll`](Self::poll) has the result.
    pub fn start(save: &Path, refresh: bool, env: LoadEnv, wake: impl Fn() + Send + 'static) -> Self {
        let (sender, events) = channel();
        let cancel = CancelToken::new();
        let (save, token) = (save.to_path_buf(), cancel.clone());
        thread::spawn(move || {
            // A send only fails when nobody wants the result anymore.
            let _ = sender.send(run(save, refresh, &env, &token));
            wake();
        });
        Self { events, cancel }
    }

    pub fn cancel(&self) {
        self.cancel.cancel();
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
