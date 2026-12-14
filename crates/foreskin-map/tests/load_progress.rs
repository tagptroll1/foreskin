//! The stages a load reports, and that a cached load reads the sprites once.

mod common;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::{Duration, SystemTime};

use common::TempDir;
use common::fake::setup;
use foreskin_data::import::CancelToken;
use foreskin_map::load::{LoadProgress, LoadStage, MapRequest, load_cached_with_sprites, load_map};
use foreskin_map::sprites::{build, cache};

#[test]
fn stages_follow_the_work_and_cached_sprites_are_returned() {
    let (tree, save, context, factorio) = setup("progress", "");
    let data = tree.join("data");
    let load = |refresh| {
        let stages = RefCell::new(Vec::new());
        let request = MapRequest {
            save: &save,
            data_dir: &data,
            refresh,
        };
        let loaded = load_map(request, &context, &factorio, &CancelToken::new(), &|progress| {
            stages.borrow_mut().push(progress.stage)
        })
        .unwrap();
        let mut stages = stages.into_inner();
        // Updates inside a stage repeat it.
        stages.dedup();
        (loaded, stages)
    };

    let ((snapshot, built), stages) = load(true);
    // The fake install has a data directory, so the sprites are made.
    assert_eq!(
        stages,
        [
            LoadStage::RunningFactorio,
            LoadStage::ReadingExport,
            LoadStage::StoringMapCache,
            LoadStage::ReadingSprites,
            LoadStage::BuildingSprites,
            LoadStage::StoringSprites,
        ]
    );

    let ((cached_snapshot, sprites), stages) = load(false);
    assert_eq!(stages, [LoadStage::ReadingMapCache, LoadStage::ReadingSprites]);
    assert_eq!(cached_snapshot, snapshot);
    assert_eq!(factorio.runs.get(), 1);
    assert_eq!(Some(&sprites), cache::load(&data, &snapshot.mods).as_ref());
    assert_eq!(sprites, built);
}

#[test]
fn a_cached_map_without_sprites_reads_the_sprite_cache_once() {
    let (tree, save, context, factorio) = setup("progress-partial", "");
    let data = tree.join("data");
    let request = MapRequest {
        save: &save,
        data_dir: &data,
        refresh: false,
    };
    let (snapshot, _) = load_map(request, &context, &factorio, &CancelToken::new(), &|_| {}).unwrap();
    std::fs::remove_file(cache::path(&data, &snapshot.mods)).unwrap();

    let stages = RefCell::new(Vec::new());
    load_map(request, &context, &factorio, &CancelToken::new(), &|progress| {
        stages.borrow_mut().push(progress.stage)
    })
    .unwrap();
    let mut stages = stages.into_inner();
    stages.dedup();
    assert_eq!(
        stages,
        [
            LoadStage::ReadingMapCache,
            LoadStage::ReadingSprites,
            LoadStage::RunningFactorio,
            LoadStage::ReadingExport,
            LoadStage::StoringMapCache,
            LoadStage::BuildingSprites,
            LoadStage::StoringSprites,
        ]
    );
}

#[test]
fn a_cache_only_load_times_the_sprite_read_as_a_stage() {
    let (tree, save, context, factorio) = setup("progress-cached", "");
    let data = tree.join("data");
    let request = MapRequest {
        save: &save,
        data_dir: &data,
        refresh: false,
    };
    let (snapshot, built) = load_map(request, &context, &factorio, &CancelToken::new(), &|_| {}).unwrap();

    let stages = RefCell::new(Vec::new());
    let record = |progress: LoadProgress| stages.borrow_mut().push(progress.stage);
    let (cached, sprites) = load_cached_with_sprites(&data, &save, &record).unwrap();
    assert_eq!(
        stages.into_inner(),
        [LoadStage::ReadingMapCache, LoadStage::ReadingSprites]
    );
    assert_eq!(cached, snapshot);
    assert_eq!(sprites, built);
    assert_eq!(factorio.runs.get(), 1);
}

fn touch_later(save: &std::path::Path) {
    let file = std::fs::File::options().write(true).open(save).unwrap();
    let later = SystemTime::now() + Duration::from_secs(3600);
    file.set_modified(later).unwrap();
}

#[test]
fn a_cached_map_is_used_until_refresh_whatever_the_save() {
    let (tree, save, context, factorio) = setup("until-refresh", "");
    // A real picture, so the built sprite set is not empty.
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::new(2, 2)
        .write_to(&mut png, image::ImageFormat::Png)
        .unwrap();
    tree.write("game/data/base/belt.png", png.into_inner());
    // Every mod of the export must be found, or no sprites are made.
    tree.write("user/mods/space-exploration_0.7.34/info.json", "{}");
    let data = tree.join("data");
    let request = |refresh| MapRequest {
        save: &save,
        data_dir: &data,
        refresh,
    };
    let cancel = CancelToken::new();
    let (snapshot, built) = load_map(request(false), &context, &factorio, &cancel, &|_| {}).unwrap();
    assert_eq!(factorio.runs.get(), 1);
    assert!(!built.is_empty());

    touch_later(&save);
    let (cached, _) = load_map(request(false), &context, &factorio, &cancel, &|_| {}).unwrap();
    assert_eq!(cached, snapshot);
    assert_eq!(factorio.runs.get(), 1);

    // Refresh runs once and reuses the non-empty sprite cache.
    let sprite_file = cache::path(&data, &snapshot.mods);
    let stored = std::fs::metadata(&sprite_file).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(50));
    let stages = RefCell::new(Vec::new());
    let (_, sprites) = load_map(request(true), &context, &factorio, &cancel, &|progress| {
        stages.borrow_mut().push(progress.stage)
    })
    .unwrap();
    assert_eq!(factorio.runs.get(), 2);
    assert_eq!(sprites, built);
    assert!(!stages.borrow().contains(&LoadStage::BuildingSprites));
    assert_eq!(std::fs::metadata(&sprite_file).unwrap().modified().unwrap(), stored);

    // An empty sprite cache is rebuilt.
    cache::store(&data, &snapshot.mods, &Default::default()).unwrap();
    let stages = RefCell::new(Vec::new());
    load_map(request(true), &context, &factorio, &cancel, &|progress| {
        stages.borrow_mut().push(progress.stage)
    })
    .unwrap();
    assert_eq!(factorio.runs.get(), 3);
    assert!(stages.borrow().contains(&LoadStage::BuildingSprites));

    // So is a missing one.
    std::fs::remove_file(&sprite_file).unwrap();
    let stages = RefCell::new(Vec::new());
    load_map(request(true), &context, &factorio, &cancel, &|progress| {
        stages.borrow_mut().push(progress.stage)
    })
    .unwrap();
    assert_eq!(factorio.runs.get(), 4);
    assert!(stages.borrow().contains(&LoadStage::BuildingSprites));
}

#[test]
fn the_cache_only_load_works_when_the_save_is_gone() {
    let (tree, save, context, factorio) = setup("save-gone", "");
    let data = tree.join("data");
    let request = MapRequest {
        save: &save,
        data_dir: &data,
        refresh: false,
    };
    let (snapshot, _) = load_map(request, &context, &factorio, &CancelToken::new(), &|_| {}).unwrap();
    std::fs::remove_file(&save).unwrap();
    let (cached, _) = load_cached_with_sprites(&data, &save, &|_| {}).unwrap();
    assert_eq!(cached, snapshot);
    assert_eq!(factorio.runs.get(), 1);
}

#[test]
fn building_sprites_reports_a_rising_fraction_ending_at_one() {
    let tree = TempDir::new("build-progress");
    tree.write("mods/keep", "");
    let definitions: String = (0..250)
        .map(|n| format!("{{\"name\":\"e{n}\",\"type\":\"container\",\"graphics\":{{}}}}\n"))
        .collect();
    let fractions = RefCell::new(Vec::new());
    let set = build(
        &definitions,
        &BTreeMap::new(),
        &tree.join("mods"),
        &tree.join("data"),
        &CancelToken::new(),
        &|fraction| fractions.borrow_mut().push(fraction),
    );
    assert!(set.is_some());
    let fractions = fractions.into_inner();
    assert!(fractions.len() > 10 && fractions.len() <= 101, "{}", fractions.len());
    assert!(fractions.windows(2).all(|pair| pair[0] <= pair[1]));
    assert_eq!(fractions.last(), Some(&1.0));
}
