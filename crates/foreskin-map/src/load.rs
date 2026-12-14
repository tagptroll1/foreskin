//! Loading the map of a save, from the caches until a refresh.

use std::fs;
use std::path::{Path, PathBuf};

use foreskin_data::import::savefile::{SaveReadContext, executable_from_log, user_data_of_save};
use foreskin_data::import::{CancelToken, FactorioRunner};

use crate::cache;
use crate::reader::{MapReadError, read_with_sprites};
use crate::snapshot::MapSnapshot;
use crate::sprites::{self, SpriteSet};

mod progress;

pub use progress::{LoadProgress, LoadStage, Stages};

/// What to load and where its caches live.
#[derive(Debug, Clone, Copy)]
pub struct MapRequest<'a> {
    pub save: &'a Path,
    /// The app's data directory; caches go to its `maps/`.
    pub data_dir: &'a Path,
    /// Read the save again, even if the map is cached; the sprites are only made if the mod set
    /// has none cached or an empty set.
    pub refresh: bool,
}

/// The cached map of a save, whatever the file's modified time, even if the file is gone, and
/// the sprites of its mods, which are empty if none are cached. Factorio is never run.
pub fn load_cached_with_sprites(
    data_dir: &Path,
    save: &Path,
    progress: &dyn Fn(LoadProgress),
) -> Option<(MapSnapshot, SpriteSet)> {
    let mut stages = Stages::new(progress);
    let snapshot = read_cached_map(data_dir, save, &mut stages)?;
    // A large set takes a while.
    stages.enter(LoadStage::ReadingSprites);
    let set = sprites::cache::load(data_dir, &snapshot.mods).unwrap_or_default();
    Some((snapshot, set))
}

fn read_cached_map(data_dir: &Path, save: &Path, stages: &mut Stages<'_>) -> Option<MapSnapshot> {
    stages.enter(LoadStage::ReadingMapCache);
    cache::load(data_dir, save)
}

/// The map of a save and the sprites of its mods, which are cached for
/// [`sprites::cache::load`]. Blocks while Factorio runs, if it has to.
pub fn load_map(
    request: MapRequest<'_>,
    context: &SaveReadContext,
    runner: &dyn FactorioRunner,
    cancel: &CancelToken,
    progress: &dyn Fn(LoadProgress),
) -> Result<(MapSnapshot, SpriteSet), MapReadError> {
    let save = request.save;
    let mut stages = Stages::new(progress);
    let cached = if request.refresh {
        None
    } else {
        stages.enter(LoadStage::ReadingMapCache);
        cache::load(request.data_dir, save)
    };
    // The sprites are only exported while Factorio runs, so without them it has to.
    let mut sprites_read = false;
    if let Some(snapshot) = cached {
        stages.enter(LoadStage::ReadingSprites);
        sprites_read = true;
        if let Some(set) = sprites::cache::load(request.data_dir, &snapshot.mods) {
            return Ok((snapshot, set));
        }
    }
    // Taken before the read, for information in the cache.
    let modified = fs::metadata(save)
        .and_then(|metadata| metadata.modified())
        .map_err(MapReadError::failed)?;
    stages.enter(LoadStage::RunningFactorio);
    let export = read_with_sprites(save, context, runner, cancel, &mut || {
        stages.enter(LoadStage::ReadingExport)
    })?;
    let snapshot = export.snapshot;
    stages.enter(LoadStage::StoringMapCache);
    if let Err(error) = cache::store(request.data_dir, save, modified, &snapshot) {
        log::error!("Could not cache the map of '{}': {error}", save.display());
    }
    let definitions = export.sprites.as_deref();
    let set = cache_sprites(request, &snapshot, definitions, sprites_read, cancel, &mut stages)?;
    Ok((snapshot, set))
}

/// The sprites of the save's mods, made unless they are cached. A cache without sprites is
/// stored when they cannot be made, so the save is not read again just for them.
fn cache_sprites(
    request: MapRequest<'_>,
    snapshot: &MapSnapshot,
    definitions: Option<&str>,
    // The cache was already read and had none, so reading it again would find none.
    already_read: bool,
    cancel: &CancelToken,
    stages: &mut Stages<'_>,
) -> Result<SpriteSet, MapReadError> {
    // A non-empty cache of the mod set is reused even when refreshing: mods keep their icons.
    if !already_read {
        stages.enter(LoadStage::ReadingSprites);
        if let Some(set) = sprites::cache::load(request.data_dir, &snapshot.mods)
            && !set.is_empty()
        {
            return Ok(set);
        }
    }
    let user = user_data_of_save(request.save);
    let set = match (definitions, user, game_data_dir(user)) {
        (Some(definitions), Some(user), Some(game)) => {
            stages.enter(LoadStage::BuildingSprites);
            sprites::build(
                definitions,
                &snapshot.mods,
                &user.join("mods"),
                &game,
                cancel,
                &|fraction| stages.fraction(fraction),
            )
            .ok_or(MapReadError::Cancelled)?
        }
        _ => SpriteSet::default(),
    };
    stages.enter(LoadStage::StoringSprites);
    if let Err(error) = sprites::cache::store(request.data_dir, &snapshot.mods, &set) {
        log::error!("Could not cache the sprites: {error}");
    }
    Ok(set)
}

/// `data` of the install that last used the user data directory.
fn game_data_dir(user: Option<&Path>) -> Option<PathBuf> {
    let log = fs::read(user?.join("factorio-current.log")).ok()?;
    let exe = executable_from_log(&String::from_utf8_lossy(&log))?;
    Some(exe.ancestors().nth(3)?.join("data"))
}
