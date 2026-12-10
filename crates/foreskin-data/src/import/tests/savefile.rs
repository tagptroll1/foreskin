use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::{TempDir, assets, factorio_version_of, fake_install};
use crate::import::savefile::*;
use crate::import::task::spawn_save_read;
use crate::import::{CancelToken, FactorioRunner, RunResult, SystemPaths};
use crate::model::NameMap;

#[derive(Clone)]
struct SaveReader {
    result: RunResult,
    mods: PathBuf,
}

impl FactorioRunner for SaveReader {
    fn run(&self, exe: &Path, args: &[OsString], _: &Path, _: &CancelToken) -> io::Result<RunResult> {
        assert!(exe.ends_with("game/bin/x64_/factorio"));
        assert!(!exe.components().any(|c| c == std::path::Component::ParentDir));
        assert_eq!(args, crate::import::runner::save_read_args("my save.zip".as_ref()));
        assert!(
            self.mods
                .join("foremansavereader_2.0.0/instrument-control.lua")
                .is_file()
        );
        assert_eq!(factorio_version_of(&self.mods.join("foremansavereader_2.0.0")), "2.1");
        let list = fs::read_to_string(self.mods.join("mod-list.json"))?;
        assert!(list.contains("foremansavereader"));
        Ok(self.result.clone())
    }
}

fn output(newline: &str) -> String {
    let export = r#"{"mods":[{"name":"base","version":"2.0.28"}],"technologies":[{"name":"automation","enabled":true},{"name":"logistics","enabled":false}],"recipes":[{"name":"gear","enabled":true}]}"#;
    ["loading", "<<<START-EXPORT-P0>>>", export, "<<<END-EXPORT-P0>>>", ""].join(newline)
}

fn setup(tag: &str) -> (TempDir, PathBuf, SaveReadContext) {
    let tree = TempDir::new(tag);
    let install = fake_install(&tree, "game", "2.1.25");
    // Linux 2.1: the `bin/x64` launcher script starts `bin/x64_/factorio`, which the log names.
    tree.write("game/bin/x64_/factorio", "");
    let log = format!(
        "   0.000 2026-01-01 Factorio 2.1.25\n   0.001 Program arguments: \"{}\" \"--x\"\n",
        install.join("bin/x64/../x64_/factorio").display()
    );
    tree.write("user/factorio-current.log", log);
    let save = tree.write("user/saves/my save.zip", "zip");
    let context = SaveReadContext {
        system: SystemPaths::linux(Some(tree.join("home"))),
        assets_dir: assets(),
        work_dir: tree.join("work"),
    };
    (tree, save, context)
}

fn reader(tree: &TempDir, result: RunResult) -> SaveReader {
    SaveReader {
        result,
        mods: tree.join("user/mods"),
    }
}

#[test]
fn enabled_technologies_and_recipes_are_read() {
    for newline in ["\n", "\r\n"] {
        let (tree, save, context) = setup("read");
        let runner = reader(&tree, RunResult::finished(output(newline), 1));
        let info = read_enabled_with(&save, &context, &runner, &CancelToken::new()).unwrap();
        assert_eq!(info.mods.get("base").map(String::as_str), Some("2.0.28"));
        assert_eq!(info.technologies.get("automation"), Some(&true));
        assert_eq!(info.technologies.get("logistics"), Some(&false));
        assert_eq!(info.recipes.get("gear"), Some(&true));
        assert!(!tree.join("user/mods/foremansavereader_2.0.0").exists());
    }
}

#[test]
fn failed_reads_remove_the_mod() {
    let (tree, save, context) = setup("failed");
    let read = |result: RunResult| {
        let error = read_enabled_with(&save, &context, &reader(&tree, result), &CancelToken::new()).unwrap_err();
        assert!(!tree.join("user/mods/foremansavereader_2.0.0").exists());
        error
    };
    assert!(matches!(read(RunResult::cancelled()), SaveReadError::Cancelled));
    let running = RunResult::finished("Is another instance already running?".into(), 1);
    assert!(matches!(read(running), SaveReadError::AnotherInstance));
    let crash = RunResult::finished("Factorio crashed".into(), 1);
    assert!(matches!(read(crash), SaveReadError::Crashed { exit_code: 1 }));
    let incomplete = read(RunResult::finished("nothing".into(), 1));
    assert!(matches!(incomplete, SaveReadError::Failed(_)));
    assert!(incomplete.to_string().starts_with("Error while reading save file."));
}

/// Stands in for Factorio running any instrument mod.
struct AnyInstrument {
    mods: PathBuf,
}

impl FactorioRunner for AnyInstrument {
    fn run(&self, _: &Path, args: &[OsString], _: &Path, _: &CancelToken) -> io::Result<RunResult> {
        assert_eq!(
            args,
            crate::import::runner::instrument_args("foreskinmap", "my save.zip".as_ref())
        );
        assert!(self.mods.join("foreskinmap_1.0.0/instrument-control.lua").is_file());
        assert_eq!(factorio_version_of(&self.mods.join("foreskinmap_1.0.0")), "2.1");
        let list = fs::read_to_string(self.mods.join("mod-list.json"))?;
        assert!(list.contains("foreskinmap"));
        Ok(RunResult::finished("printed".into(), 1))
    }
}

#[test]
fn an_instrument_mod_is_installed_for_the_run_only() {
    let (tree, save, context) = setup("instrument");
    let instrument = InstrumentMod {
        folder: "foreskinmap_1.0.0",
        name: "foreskinmap",
        files: &["info.json", "instrument-control.lua"],
    };
    let runner = AnyInstrument {
        mods: tree.join("user/mods"),
    };
    let output = run_instrument_mod(&save, &context, &instrument, &runner, &CancelToken::new()).unwrap();
    assert_eq!(output, "printed");
    assert!(!tree.join("user/mods/foreskinmap_1.0.0").exists());
}

#[test]
fn a_log_naming_no_factorio_is_refused() {
    let (tree, save, context) = setup("nolog");
    let runner = reader(&tree, RunResult::cancelled());
    tree.write("user/factorio-current.log", "nothing here");
    let error = read_enabled_with(&save, &context, &runner, &CancelToken::new()).unwrap_err();
    assert!(matches!(error, SaveReadError::UnsupportedVersion(_)));
    fs::remove_file(tree.join("user/factorio-current.log")).unwrap();
    let error = read_enabled_with(&save, &context, &runner, &CancelToken::new()).unwrap_err();
    assert!(matches!(error, SaveReadError::Failed(_)));
}

#[test]
fn save_read_task_sends_its_result() {
    let (tree, save, context) = setup("task");
    let runner = reader(&tree, RunResult::finished(output("\n"), 1));
    let task = spawn_save_read(save, context, runner);
    let info = task.events.recv().unwrap().unwrap();
    assert_eq!(info.recipes.get("gear"), Some(&true));
}

#[test]
fn user_data_is_found_from_the_save_and_the_log() {
    let save = Path::new("/u/Saves/sub/a.zip");
    assert_eq!(user_data_of_save(save), Some(Path::new("/u")));
    assert_eq!(user_data_of_save(Path::new("/u/a.zip")), None);
    let log = "1 program Arguments: \"C:\\F\\factorio.exe\" \"x\"\n2 other \"y\"";
    assert_eq!(executable_from_log(log), Some(PathBuf::from("C:\\F\\factorio.exe")));
    assert_eq!(executable_from_log("Program arguments: none"), None);
    let linux = "Program arguments: \"/s/Factorio/bin/x64/../x64_/factorio\" \"--x\"";
    assert_eq!(
        executable_from_log(linux),
        Some(PathBuf::from("/s/Factorio/bin/x64_/factorio"))
    );
}

#[test]
fn the_save_dialog_starts_in_the_remembered_or_detected_folder() {
    let tree = TempDir::new("default");
    let install = fake_install(&tree, ".factorio", "2.0.28");
    let system = SystemPaths::linux(Some(tree.path().to_path_buf()));
    tree.write("other/factorio-current.log", "");
    let last = tree.join("other/saves");
    assert_eq!(default_save_location(&system, Some(&last)), Some(last.clone()));
    let stale = tree.join("gone/saves");
    assert_eq!(
        default_save_location(&system, Some(&stale)),
        Some(install.join("saves"))
    );
}

#[test]
fn differing_mods_are_listed() {
    let map = |entries: &[(&str, &str)]| {
        let mut map = NameMap::default();
        for (name, version) in entries {
            map.insert(*name, version.to_string());
        }
        map
    };
    let preset = map(&[
        ("core", "1"),
        ("a", "1"),
        ("b", "1"),
        ("c", "1"),
        ("foremanexport", "1"),
    ]);
    assert_eq!(
        mod_mismatch_message(&preset, &map(&[("a", "1"), ("b", "1"), ("c", "1")])),
        None
    );
    let message = mod_mismatch_message(&preset, &map(&[("b", "2"), ("d", "1"), ("e", "1")])).unwrap();
    assert_eq!(
        message,
        "selected save file mods do not match preset mods; out of {0} mods:\nMissing Mods: a, c\n\
         Wrong Version Mods: b\nAdded Mods: d, e\nAre you sure you wish to use this save file?"
    );
}
