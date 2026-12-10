//! Loading through a fake Factorio that "exports" the fixture.

mod common;

use std::cell::Cell;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};

use common::{TempDir, fixture};
use foreskin_data::import::runner::instrument_args;
use foreskin_data::import::savefile::SaveReadContext;
use foreskin_data::import::{CancelToken, FactorioRunner, RunResult, SystemPaths};
use foreskin_map::load::{MapRequest, load_map};
use foreskin_map::reader::{MapReadError, read_map};
use foreskin_map::sprites::{Facing, Variant, cache};
use image::{ImageFormat, RgbaImage};

struct FakeFactorio {
    user: PathBuf,
    result: RunResult,
    runs: Cell<u32>,
}

impl FactorioRunner for FakeFactorio {
    fn run(&self, _: &Path, args: &[OsString], _: &Path, _: &CancelToken) -> io::Result<RunResult> {
        self.runs.set(self.runs.get() + 1);
        assert_eq!(args, instrument_args("foreskinmap", "base.zip".as_ref()));
        for script in ["instrument-control.lua", "instrument-after-data.lua"] {
            assert!(self.user.join("mods/foreskinmap_1.0.0").join(script).is_file());
        }
        let output = self.user.join("script-output/foreskin-map");
        assert!(!output.exists(), "left over output is removed before the run");
        fs::create_dir_all(&output)?;
        for file in ["index.json", "surface-4.jsonl"] {
            fs::copy(fixture().join(file), output.join(file))?;
        }
        let sprite = r#"{"name":"transport-belt","type":"container",
            "graphics":{"main":{"filename":"__base__/belt.png","size":2}}}"#;
        fs::write(output.join("sprites.jsonl"), sprite.replace('\n', ""))?;
        Ok(self.result.clone())
    }
}

fn setup(tag: &str, output: &str) -> (TempDir, PathBuf, SaveReadContext, FakeFactorio) {
    let tree = TempDir::new(tag);
    let exe = tree.write("game/bin/x64/factorio", "");
    tree.write(
        "game/config-path.cfg",
        "config-path=__PATH__executable__/../../config\nuse-system-read-write-data-directories=false\n",
    );
    tree.write(
        "game/config/config.ini",
        "[path]\nread-data=__PATH__executable__/../../data\nwrite-data=__PATH__executable__/../..\n",
    );
    tree.write("game/data/base/info.json", r#"{"name": "base", "version": "2.0.60"}"#);
    let log = format!("0.001 Program arguments: \"{}\"\n", exe.display());
    tree.write("user/factorio-current.log", log);
    tree.write("user/script-output/foreskin-map/surface-4.jsonl", "left over");
    let save = tree.write("user/saves/base.zip", "zip");
    let context = SaveReadContext {
        system: SystemPaths::linux(Some(tree.join("home"))),
        assets_dir: Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"),
        work_dir: tree.join("work"),
    };
    let factorio = FakeFactorio {
        user: tree.join("user"),
        result: RunResult::finished(output.into(), 1),
        runs: Cell::new(0),
    };
    (tree, save, context, factorio)
}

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
        load_map(request, &context, &factorio, &CancelToken::new()).unwrap()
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
    let load = || load_map(request, &context, &factorio, &CancelToken::new()).unwrap();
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
