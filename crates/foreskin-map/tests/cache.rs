mod common;

use std::fs::File;
use std::time::{Duration, SystemTime};

use common::{TempDir, fixture};
use foreskin_map::cache;
use foreskin_map::reader::parse_export;

#[test]
fn a_stored_snapshot_is_loaded_whatever_the_saves_modified_time() {
    let tree = TempDir::new("cache");
    let save = tree.write("saves/my base.zip", "zip");
    let data = tree.join("data");
    let modified = |time: SystemTime| {
        let file = File::options().write(true).open(&save).unwrap();
        file.set_modified(time).unwrap();
        std::fs::metadata(&save).unwrap().modified().unwrap()
    };
    let first = modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000));
    let map = parse_export(&fixture()).unwrap();

    assert_eq!(cache::load(&data, &save), None);
    cache::store(&data, &save, first, &map).unwrap();
    assert!(data.join("maps/my base.fmapdata").is_file());
    assert_eq!(cache::load(&data, &save), Some(map.clone()));

    // The save changed an hour later: the cache still holds.
    modified(first + Duration::from_secs(3600));
    assert_eq!(cache::load(&data, &save), Some(map.clone()));
    // Also when the save is gone.
    std::fs::remove_file(&save).unwrap();
    assert_eq!(cache::load(&data, &save), Some(map));
    // A save of the same name elsewhere is another save.
    let other = tree.join("other/saves/my base.zip");
    assert_eq!(cache::load(&data, &other), None);
}

#[test]
fn a_cache_of_the_previous_format_is_read_again() {
    let tree = TempDir::new("old-format");
    let save = tree.write("saves/a.zip", "zip");
    let data = tree.join("data");
    let modified = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    let map = parse_export(&fixture()).unwrap();
    let stored = serde_json::json!({ "format": 1, "save": save, "modified": modified, "snapshot": map });
    let bytes = zstd::encode_all(serde_json::to_vec(&stored).unwrap().as_slice(), 3).unwrap();
    tree.write("data/maps/a.fmapdata", "");
    std::fs::write(cache::cache_path(&data, &save), bytes).unwrap();
    assert_eq!(cache::load(&data, &save), None);
}

#[test]
fn a_damaged_cache_is_a_miss() {
    let tree = TempDir::new("damaged");
    let save = tree.write("saves/a.zip", "zip");
    tree.write("data/maps/a.fmapdata", "not zstd");
    assert_eq!(cache::load(&tree.join("data"), &save), None);
}
