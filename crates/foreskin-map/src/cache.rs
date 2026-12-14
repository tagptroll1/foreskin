//! Snapshots on disk: `<data dir>/maps/<save file stem>.fmapdata`, zstd-compressed JSON.

use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::snapshot::MapSnapshot;

/// Raised whenever the snapshot model changes, so older caches are read again.
const FORMAT: u32 = 2;

#[derive(Serialize)]
struct Stored<'a> {
    format: u32,
    save: &'a Path,
    modified: SystemTime,
    snapshot: &'a MapSnapshot,
}

#[derive(Deserialize)]
struct Loaded {
    format: u32,
    save: PathBuf,
    // Stored for information only.
    #[allow(dead_code)]
    modified: SystemTime,
    snapshot: MapSnapshot,
}

pub fn cache_path(data_dir: &Path, save: &Path) -> PathBuf {
    let mut name = save.file_stem().unwrap_or_default().to_os_string();
    name.push(".fmapdata");
    data_dir.join("maps").join(name)
}

/// The cached map of a save, if it was stored for this path in the current format. The save's
/// modification time does not matter: the cache holds until the map is refreshed, and the save
/// need not exist. An unreadable cache is a miss.
pub fn load(data_dir: &Path, save: &Path) -> Option<MapSnapshot> {
    let path = cache_path(data_dir, save);
    match read(&path) {
        Ok(stored) => {
            let current = stored.format == FORMAT && stored.save == save;
            current.then_some(stored.snapshot)
        }
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                log::warn!("Ignoring the map cache {}: {error}", path.display());
            }
            None
        }
    }
}

fn read(path: &Path) -> io::Result<Loaded> {
    let decoder = zstd::Decoder::new(File::open(path)?)?;
    Ok(serde_json::from_reader(BufReader::new(decoder))?)
}

/// Stores the map of a save as it was at `modified`.
pub fn store(data_dir: &Path, save: &Path, modified: SystemTime, snapshot: &MapSnapshot) -> io::Result<()> {
    let path = cache_path(data_dir, save);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    // Written aside and renamed, so a crash never leaves half a cache.
    let partial = path.with_extension("fmapdata.part");
    let encoder = zstd::Encoder::new(File::create(&partial)?, 3)?;
    let mut writer = BufWriter::new(encoder);
    let stored = Stored {
        format: FORMAT,
        save,
        modified,
        snapshot,
    };
    serde_json::to_writer(&mut writer, &stored)?;
    writer.flush()?;
    writer.into_inner().map_err(io::IntoInnerError::into_error)?.finish()?;
    fs::rename(partial, path)
}
