//! Loading the map of a save, from the caches when the save is unchanged.

use std::fs;
use std::path::{Path, PathBuf};

use foreskin_data::import::savefile::{SaveReadContext, executable_from_log, user_data_of_save};
use foreskin_data::import::{CancelToken, FactorioRunner};

use crate::cache;
use crate::reader::{MapReadError, read_with_sprites};
use crate::snapshot::MapSnapshot;
use crate::sprites;

/// What to load and where its caches live.
#[derive(Debug, Clone, Copy)]
pub struct MapRequest<'a> {
    pub save: &'a Path,
    /// The app's data directory; caches go to its `maps/`.
    pub data_dir: &'a Path,
    /// Read the save, and make the sprites, again even if the caches are current.
    pub refresh: bool,
}

/// The cached map of a save, if it is still that of the file. Factorio is never run.
pub fn load_cached(data_dir: &Path, save: &Path) -> Option<MapSnapshot> {
    let modified = fs::metadata(save).and_then(|metadata| metadata.modified()).ok()?;
    cache::load(data_dir, save, modified)
}

/// The map of a save, with the sprites of its mods cached for [`sprites::cache::load`]. Blocks
/// while Factorio runs, if it has to.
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
    // The sprites are only exported while Factorio runs, so without them it has to.
    if let Some(snapshot) = cached
        && sprites::cache::load(request.data_dir, &snapshot.mods).is_some()
    {
        return Ok(snapshot);
    }
    let export = read_with_sprites(save, context, runner, cancel)?;
    let snapshot = export.snapshot;
    if let Err(error) = cache::store(request.data_dir, save, modified, &snapshot) {
        log::error!("Could not cache the map of '{}': {error}", save.display());
    }
    cache_sprites(request, &snapshot, export.sprites.as_deref(), cancel)?;
    Ok(snapshot)
}

/// Makes the sprites of the save's mods unless they are cached. A cache without sprites is
/// stored when they cannot be made, so the save is not read again just for them.
fn cache_sprites(
    request: MapRequest<'_>,
    snapshot: &MapSnapshot,
    definitions: Option<&str>,
    cancel: &CancelToken,
) -> Result<(), MapReadError> {
    let cached = sprites::cache::load(request.data_dir, &snapshot.mods);
    if !request.refresh && cached.is_some_and(|set| !set.is_empty()) {
        return Ok(());
    }
    let user = user_data_of_save(request.save);
    let set = match (definitions, user, game_data_dir(user)) {
        (Some(definitions), Some(user), Some(game)) => {
            sprites::build(definitions, &snapshot.mods, &user.join("mods"), &game, cancel)
                .ok_or(MapReadError::Cancelled)?
        }
        _ => sprites::SpriteSet::default(),
    };
    if let Err(error) = sprites::cache::store(request.data_dir, &snapshot.mods, &set) {
        log::error!("Could not cache the sprites: {error}");
    }
    Ok(())
}

/// `data` of the install that last used the user data directory.
fn game_data_dir(user: Option<&Path>) -> Option<PathBuf> {
    let log = fs::read(user?.join("factorio-current.log")).ok()?;
    let exe = executable_from_log(&String::from_utf8_lossy(&log))?;
    Some(exe.ancestors().nth(3)?.join("data"))
}
