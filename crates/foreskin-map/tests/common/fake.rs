//! A Factorio that "exports" the fixture, and the install and save it runs on.

use std::cell::Cell;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::{TempDir, fixture};
use foreskin_data::import::runner::instrument_args;
use foreskin_data::import::savefile::SaveReadContext;
use foreskin_data::import::{CancelToken, FactorioRunner, RunResult, SystemPaths};

pub struct FakeFactorio {
    pub user: PathBuf,
    pub result: RunResult,
    pub runs: Cell<u32>,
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
            "graphics":{"main":{"sheet":{"filename":"__base__/belt.png","size":2}}}}"#;
        fs::write(output.join("sprites.jsonl"), sprite.replace('\n', ""))?;
        Ok(self.result.clone())
    }
}

pub fn setup(tag: &str, output: &str) -> (TempDir, PathBuf, SaveReadContext, FakeFactorio) {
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
