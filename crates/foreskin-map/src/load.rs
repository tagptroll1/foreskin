//! Loading the map of a save, from the cache when the save is unchanged.

use std::fs;
use std::path::Path;

use foreskin_data::import::savefile::SaveReadContext;
use foreskin_data::import::{CancelToken, FactorioRunner};

use crate::cache;
use crate::reader::{MapReadError, read_map};
use crate::snapshot::MapSnapshot;

/// What to load and where its cache lives.
#[derive(Debug, Clone, Copy)]
pub struct MapRequest<'a> {
    pub save: &'a Path,
    /// The app's data directory; caches go to its `maps/`.
    pub data_dir: &'a Path,
    /// Read the save again even if the cache is current.
    pub refresh: bool,
}

/// The map of a save. Blocks while Factorio runs, if it has to.
pub fn load_map(
    request: MapRequest<'_>,
    context: &SaveReadContext,
    runner: &dyn FactorioRunner,
    cancel: &CancelToken,
) -> Result<MapSnapshot, MapReadError> {
    let save = request.save;
    // Taken before the read: a save written meanwhile is read again next time.
    let modified = fs::metadata(save)
        .and_then(|metadata| metadata.modified())
        .map_err(MapReadError::failed)?;
    let cached = if request.refresh {
        None
    } else {
        cache::load(request.data_dir, save, modified)
    };
    if let Some(snapshot) = cached {
        return Ok(snapshot);
    }
    let snapshot = read_map(save, context, runner, cancel)?;
    if let Err(error) = cache::store(request.data_dir, save, modified, &snapshot) {
        log::error!("Could not cache the map of '{}': {error}", save.display());
    }
    Ok(snapshot)
}
