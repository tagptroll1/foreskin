//! Loading through a fake Factorio that "exports" the fixture.

mod common;

use std::fs;
use std::io::Cursor;

use common::TempDir;
use common::fake::setup;
use foreskin_data::import::CancelToken;
use foreskin_map::load::{MapRequest, load_map};
use foreskin_map::reader::{MapReadError, read_map};
use foreskin_map::sprites::{Facing, Variant, cache};
use image::{ImageFormat, RgbaImage};

fn assert_cleaned_up(tree: &TempDir) {
    assert!(!tree.join("user/mods/foreskinmap_1.0.0").exists());
    assert!(!tree.join("user/script-output/foreskin-map").exists());
}

#[test]
fn a_map_is_read_once_until_refreshed() {
    let (tree, save, context, factorio) = setup("load", "");
    let data = tree.join("data");
    let load = |refresh| {
        let request = MapRequest {
            save: &save,
            data_dir: &data,
            refresh,
        };
        load_map(request, &context, &factorio, &CancelToken::new(), &|_| {})
            .unwrap()
            .0
    };
    let first = load(false);
    assert_eq!(first.surfaces[0].label, "Nauvis");
    assert_cleaned_up(&tree);
    assert_eq!(load(false), first);
    assert_eq!(factorio.runs.get(), 1);
    assert_eq!(load(true), first);
    assert_eq!(factorio.runs.get(), 2);
}

#[test]
fn loading_a_map_caches_its_sprites() {
    let (tree, save, context, factorio) = setup("map-sprites", "");
    tree.write("user/mods/space-exploration_0.7.34/info.json", "{}");
    let mut png = Cursor::new(Vec::new());
    RgbaImage::new(2, 2).write_to(&mut png, ImageFormat::Png).unwrap();
    tree.write("game/data/base/belt.png", png.into_inner());
    let data = tree.join("data");
    let request = MapRequest {
        save: &save,
        data_dir: &data,
        refresh: false,
    };
    let load = || {
        load_map(request, &context, &factorio, &CancelToken::new(), &|_| {})
            .unwrap()
            .0
    };
    let snapshot = load();
    let sprites = cache::load(&data, &snapshot.mods).unwrap();
    assert!(sprites.get("transport-belt", Variant::Facing(Facing::North)).is_some());

    load();
    assert_eq!(factorio.runs.get(), 1);
    // Only a run of the game exports the definitions again.
    fs::remove_file(cache::path(&data, &snapshot.mods)).unwrap();
    load();
    assert_eq!(factorio.runs.get(), 2);
    assert_eq!(cache::load(&data, &snapshot.mods), Some(sprites));
}

#[test]
fn a_running_game_asks_to_be_closed() {
    let (tree, save, context, factorio) = setup("running", "Is another instance already running?");
    let error = read_map(&save, &context, &factorio, &CancelToken::new()).unwrap_err();
    assert!(matches!(error, MapReadError::AnotherInstance));
    assert_eq!(
        error.user_message().as_deref(),
        Some("Factorio is running. Close the game and load the map again.")
    );
    assert_cleaned_up(&tree);
}
