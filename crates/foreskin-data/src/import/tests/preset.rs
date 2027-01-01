//! The whole import against a scripted Factorio.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{Value, json};

use super::{TempDir, assets, factorio_version_of, fake_install, png, solid};
use crate::icons::read_foic;
use crate::import::export::{localised_names, section};
use crate::import::preset::{FAILURE_LOG, ImportObserver};
use crate::import::task::{ImportEvent, spawn_import};
use crate::import::{
    CancelToken, FactorioRunner, ImportError, ImportRequest, MissingIcons, Phase, RunResult, SystemPaths, import_preset,
};
use crate::load::{export_format, prep_preset, read_preset_info};

#[derive(Clone)]
enum Step {
    /// The create step writes the save.
    Save,
    Print(String, i32),
    Cancel,
}

struct FakeFactorio {
    create: Step,
    export: Step,
    mods: PathBuf,
    calls: Mutex<Vec<Vec<OsString>>>,
}

impl FactorioRunner for &'static FakeFactorio {
    fn run(&self, exe: &Path, args: &[OsString], work_dir: &Path, cancel: &CancelToken) -> io::Result<RunResult> {
        (**self).run(exe, args, work_dir, cancel)
    }
}

impl FactorioRunner for FakeFactorio {
    fn run(&self, exe: &Path, args: &[OsString], work_dir: &Path, cancel: &CancelToken) -> io::Result<RunResult> {
        assert!(exe.ends_with("bin/x64/factorio"));
        self.calls.lock().unwrap().push(args.to_vec());
        let creating = args.iter().any(|a| a == "--create");
        if !creating {
            // The export mod is in place and switched on for this run.
            assert!(self.mods.join("foremanexport_2.0.0/instrument-control.lua").is_file());
            assert!(
                self.mods
                    .join("foremanexport_2.0.0/instrument-after-data.lua")
                    .is_file()
            );
            // Marked for the installed 2.1, which refuses mods made for 2.0.
            assert_eq!(factorio_version_of(&self.mods.join("foremanexport_2.0.0")), "2.1");
            assert_eq!(mod_entry(&self.mods, "foremanexport"), Some(true));
        }
        Ok(match if creating { &self.create } else { &self.export } {
            Step::Save => {
                fs::write(work_dir.join("temp-save.zip"), "save")?;
                RunResult::finished("Creating new map".into(), 0)
            }
            Step::Print(output, code) => RunResult::finished(output.clone(), *code),
            Step::Cancel => {
                cancel.cancel();
                RunResult::cancelled()
            }
        })
    }
}

/// `enabled` of a `mod-list.json` entry.
fn mod_entry(mods: &Path, name: &str) -> Option<bool> {
    let text = fs::read_to_string(mods.join("mod-list.json")).unwrap();
    let list: Value = serde_json::from_str(&text).unwrap();
    let entries = list["mods"].as_array().unwrap();
    entries.iter().find(|e| e["name"] == name)?["enabled"].as_bool()
}

fn export_output(newline: &str) -> String {
    let icons = json!({"items": [{
        "icon_name": "icon.i.plate",
        "icon_data": {"icon": "__TestMod__/graphics/plate.png", "icon_size": 64}
    }]});
    let data = json!({
        "mods": [{"name": "base", "version": "2.0.28"}, {"name": "TestMod", "version": "1.0.0"}],
        "items": [{"name": "plate", "lid": "$0", "order": "a"}, {"name": "x", "lid": "$1"}],
        "difficulty": [0, 0],
        "foreman_export_version": 1
    });
    let lines = [
        "   0.1 Loading".to_string(),
        "<<<START-EXPORT-P1>>>".into(),
        icons.to_string(),
        "<<<END-EXPORT-P1>>>".into(),
        "<<<START-EXPORT-LN>>>".into(),
        "<#~#>".into(),
        "Iron plate".into(),
        "<#~#>".into(),
        "<#~#>".into(),
        "Unknown key: \"item-name.x\"".into(),
        "<#~#>".into(),
        "<<<END-EXPORT-LN>>>".into(),
        "<<<START-EXPORT-P2>>>".into(),
        data.to_string(),
        "<<<END-EXPORT-P2>>>".into(),
        "Error: ENDEXPORTANDJUSTDIE".into(),
    ];
    lines.join(newline)
}

struct Setup {
    tree: TempDir,
    request: ImportRequest,
}

impl Setup {
    fn new(tag: &str) -> Self {
        let tree = TempDir::new(tag);
        let install = fake_install(&tree, "game", "2.1.25");
        tree.write(
            "game/mods/mod-list.json",
            r#"{"mods": [{"name": "base", "enabled": true}]}"#,
        );
        tree.write(
            "game/mods/TestMod_1.0.0/graphics/plate.png",
            png(&solid(64, 64, [200, 100, 50, 255])),
        );
        let request = ImportRequest {
            preset_name: "My preset 2.0".into(),
            install_path: install,
            mods_path: None,
            system: SystemPaths::linux(Some(tree.join("home"))),
            assets_dir: assets(),
            presets_dir: tree.join("presets"),
            work_dir: tree.join("work"),
        };
        Self { tree, request }
    }

    fn mods(&self) -> PathBuf {
        // Separate joins: "game/mods" keeps the `/` on Windows, the code under test yields `\`.
        self.tree.join("game").join("mods")
    }

    fn factorio(&self, create: Step, export: Step) -> FakeFactorio {
        FakeFactorio {
            create,
            export,
            mods: self.mods(),
            calls: Mutex::new(Vec::new()),
        }
    }

    fn good(&self) -> FakeFactorio {
        self.factorio(Step::Save, Step::Print(export_output("\n"), 1))
    }

    fn assert_cleaned(&self) {
        assert!(!self.mods().join("foremanexport_2.0.0").exists());
        assert!(!self.tree.join("work/temp-save.zip").exists());
        assert_eq!(mod_entry(&self.mods(), "foremanexport"), None);
        assert_eq!(mod_entry(&self.mods(), "base"), Some(true));
    }

    fn preset_file(&self, extension: &str) -> PathBuf {
        self.tree.join(&format!("presets/My preset 2.0{extension}"))
    }

    /// Which of `.pjson`, `.json` and `.dat` exist.
    fn preset_files_exist(&self) -> [bool; 3] {
        PRESET_EXTENSIONS.map(|extension| self.preset_file(extension).exists())
    }
}

const PRESET_EXTENSIONS: [&str; 3] = [".pjson", ".json", ".dat"];

#[derive(Default)]
struct Observer {
    steps: Vec<(i32, String)>,
    keep_missing: bool,
    asked: Option<MissingIcons>,
    cancel_at_icons: Option<CancelToken>,
    cancel_at_question: Option<CancelToken>,
}

impl ImportObserver for Observer {
    fn progress(&mut self, percent: i32, status: &str) {
        if let Some(cancel) = self.cancel_at_icons.as_ref().filter(|_| status == "Creating icons.") {
            cancel.cancel();
        }
        self.steps.push((percent, status.to_string()));
    }

    fn confirm_missing_icons(&mut self, missing: MissingIcons) -> bool {
        self.asked = Some(missing);
        if let Some(cancel) = &self.cancel_at_question {
            cancel.cancel();
        }
        self.keep_missing
    }
}

fn fail(setup: &Setup, factorio: &FakeFactorio) -> ImportError {
    let result = import_preset(&setup.request, factorio, &CancelToken::new(), &mut Observer::default());
    let error = result.unwrap_err();
    setup.assert_cleaned();
    error
}

#[test]
fn export_sections_work_with_both_line_endings() {
    for newline in ["\n", "\r\n"] {
        let output = export_output(newline);
        let data = section(&output, "P2").unwrap();
        assert!(data.starts_with('{') && data.ends_with('}'));
        assert_eq!(
            localised_names(section(&output, "LN").unwrap()),
            ["Iron plate", "item-name.x"]
        );
    }
    assert_eq!(section("<<<START-EXPORT-P2>>>\n{}", "P2"), None);
}

#[test]
fn import_writes_the_preset_files_and_cleans_up() {
    let setup = Setup::new("good");
    let factorio = setup.good();
    let mut observer = Observer::default();
    let preset = import_preset(&setup.request, &factorio, &CancelToken::new(), &mut observer).unwrap();
    setup.assert_cleaned();

    let calls = factorio.calls.lock().unwrap();
    assert_eq!(
        *calls,
        [
            crate::import::runner::create_save_args(&setup.mods()),
            crate::import::runner::export_args(&setup.mods()),
        ]
    );

    assert_eq!(preset.export_path(), setup.preset_file(".pjson"));
    let text = fs::read_to_string(setup.preset_file(".pjson")).unwrap();
    let data: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        data["items"][0],
        json!({"name": "plate", "order": "a", "localised_name": "Iron plate"})
    );
    assert_eq!(data["items"][1], json!({"name": "x", "localised_name": "item-name.x"}));
    assert_eq!(data["foreman_export_version"], export_format::CURRENT_VERSION);
    // Property order is kept.
    assert!(text.find("\"order\"").unwrap() < text.find("\"localised_name\"").unwrap());

    assert_eq!(
        fs::read(setup.preset_file(".json")).unwrap(),
        fs::read(assets().join("baseCustom.json")).unwrap()
    );
    assert!(prep_preset(&preset).is_ok());
    let info = read_preset_info(&preset);
    assert_eq!(info.mod_list.unwrap().get("TestMod").map(String::as_str), Some("1.0.0"));

    let icons = read_foic(preset.icon_cache_path(), |_, _| {}).unwrap();
    assert_eq!(icons.len(), 1);
    assert_eq!(icons["icon.i.plate"].color, [255, 199, 99, 49]);

    let expected = [
        (10, "Running Factorio - creating test save."),
        (20, "Running Factorio - foreman export scripts."),
        (25, "Processing mod files."),
        (30, "Creating icons."),
        (30, ""),
    ];
    let steps: Vec<_> = observer.steps.iter().map(|(p, s)| (*p, s.as_str())).collect();
    assert_eq!(steps, expected);
    assert_eq!(observer.asked, None);
}

#[test]
fn failures_of_the_create_run_clean_up() {
    let setup = Setup::new("create");
    let running = Step::Print("Is another instance already running?".into(), 1);
    let error = fail(&setup, &setup.factorio(running, Step::Cancel));
    assert!(matches!(error, ImportError::AnotherInstance));

    let crash = Step::Print("Factorio crashed".into(), 1);
    let error = fail(&setup, &setup.factorio(crash, Step::Cancel));
    assert!(matches!(
        error,
        ImportError::Crashed {
            phase: Phase::CreateSave,
            ..
        }
    ));
    assert!(
        error
            .to_string()
            .starts_with("Factorio crashed while creating the test save")
    );

    // A save left over from before does not count.
    setup.tree.write("work/temp-save.zip", "old");
    let nothing = Step::Print("exited early".into(), 2);
    let error = fail(&setup, &setup.factorio(nothing, Step::Cancel));
    assert!(matches!(error, ImportError::NoTestSave { exit_code: 2 }));
    let log = fs::read_to_string(setup.tree.join("work").join(FAILURE_LOG)).unwrap();
    assert_eq!(log, "exited early");
}

#[test]
fn failures_of_the_export_run_remove_the_mod() {
    let setup = Setup::new("export");
    let run = |output: &str, code| fail(&setup, &setup.factorio(Step::Save, Step::Print(output.into(), code)));

    assert!(matches!(
        run("Received SIGSEGV", 139),
        ImportError::Crashed {
            phase: Phase::Export,
            exit_code: 139
        }
    ));
    assert!(matches!(
        run("Is another instance already running?", 1),
        ImportError::AnotherInstance
    ));
    assert!(matches!(
        run("temp-save.zip does not exist", 1),
        ImportError::TestSaveNotLoaded
    ));
    assert!(matches!(run("<<<END-EXPORT-P1>>>", 1), ImportError::ModConflict));
    let broken = export_output("\n").replace("\"difficulty\"", "difficulty");
    assert!(matches!(run(&broken, 1), ImportError::Parse(_)));
    let log = fs::read_to_string(setup.tree.join("work").join(FAILURE_LOG)).unwrap();
    assert_eq!(log, broken);
    assert!(!setup.preset_file(".pjson").exists());
}

#[test]
fn cancelling_a_run_cleans_up_silently() {
    let setup = Setup::new("cancelled");
    for (create, export) in [(Step::Cancel, Step::Cancel), (Step::Save, Step::Cancel)] {
        let error = fail(&setup, &setup.factorio(create, export));
        assert!(matches!(error, ImportError::Cancelled));
        assert_eq!(error.user_message(), None);
        assert!(!setup.preset_file(".pjson").exists());
    }
}

#[test]
fn cancelling_the_icons_writes_no_preset() {
    let setup = Setup::new("iconcancel");
    let cancel = CancelToken::new();
    let mut observer = Observer {
        cancel_at_icons: Some(cancel.clone()),
        ..Observer::default()
    };
    let result = import_preset(&setup.request, &setup.good(), &cancel, &mut observer);
    assert!(matches!(result, Err(ImportError::Cancelled)));
    setup.assert_cleaned();
    assert_eq!(setup.preset_files_exist(), [false; 3]);
}

#[test]
fn an_unfinished_import_leaves_the_existing_preset_untouched() {
    let setup = Setup::new("untouched");
    fs::create_dir_all(&setup.request.presets_dir).unwrap();
    let old = PRESET_EXTENSIONS.map(|extension| format!("old {extension}").into_bytes());
    for (extension, contents) in PRESET_EXTENSIONS.iter().zip(&old) {
        fs::write(setup.preset_file(extension), contents).unwrap();
    }
    let read = || PRESET_EXTENSIONS.map(|extension| fs::read(setup.preset_file(extension)).unwrap());
    let import = |cancel: &CancelToken, observer: &mut Observer| {
        let result = import_preset(&setup.request, &setup.good(), cancel, observer);
        setup.assert_cleaned();
        result
    };

    let cancel = CancelToken::new();
    let mut observer = Observer {
        cancel_at_icons: Some(cancel.clone()),
        ..Observer::default()
    };
    assert!(matches!(import(&cancel, &mut observer), Err(ImportError::Cancelled)));
    assert_eq!(read(), old);

    let mod_dir = setup.mods().join("TestMod_1.0.0");
    let moved = setup.tree.join("TestMod_1.0.0");
    fs::rename(&mod_dir, &moved).unwrap();
    let result = import(&CancelToken::new(), &mut Observer::default());
    assert!(matches!(result, Err(ImportError::ModInconsistency)));
    assert_eq!(read(), old);
    fs::rename(&moved, &mod_dir).unwrap();

    let image = mod_dir.join("graphics/plate.png");
    fs::remove_file(&image).unwrap();
    let result = import(&CancelToken::new(), &mut Observer::default());
    assert!(matches!(result, Err(ImportError::MissingIconsDeclined)));
    assert_eq!(read(), old);

    // A cancel while the question is open wins over "Yes".
    let cancel = CancelToken::new();
    let mut observer = Observer {
        keep_missing: true,
        cancel_at_question: Some(cancel.clone()),
        ..Observer::default()
    };
    assert!(matches!(import(&cancel, &mut observer), Err(ImportError::Cancelled)));
    assert_eq!(read(), old);

    setup.tree.write(
        "game/mods/TestMod_1.0.0/graphics/plate.png",
        png(&solid(64, 64, [200, 100, 50, 255])),
    );
    import(&CancelToken::new(), &mut Observer::default()).unwrap();
    for (new, old) in read().iter().zip(&old) {
        assert_ne!(new, old);
    }
}

#[test]
fn missing_mod_is_an_inconsistency() {
    let setup = Setup::new("nomod");
    fs::remove_dir_all(setup.mods().join("TestMod_1.0.0")).unwrap();
    let error = fail(&setup, &setup.good());
    assert!(matches!(error, ImportError::ModInconsistency));
}

#[test]
fn missing_icons_are_confirmed_by_the_user() {
    let setup = Setup::new("noicon");
    fs::remove_file(setup.mods().join("TestMod_1.0.0/graphics/plate.png")).unwrap();
    let error = fail(&setup, &setup.good());
    assert!(matches!(error, ImportError::MissingIconsDeclined));
    assert_eq!(setup.preset_files_exist(), [false; 3]);

    let mut observer = Observer {
        keep_missing: true,
        ..Observer::default()
    };
    import_preset(&setup.request, &setup.good(), &CancelToken::new(), &mut observer).unwrap();
    let missing = observer.asked.unwrap();
    assert_eq!(missing, MissingIcons { failed: 1, total: 1 });
    assert!(missing.message().starts_with("1/1 images that were processed"));
    assert_eq!(setup.preset_files_exist(), [true; 3]);
    setup.assert_cleaned();
}

#[test]
fn unavailable_mod_files_are_reported() {
    let mut setup = Setup::new("noassets");
    setup.request.assets_dir = setup.tree.join("no-assets");
    let error = fail(&setup, &setup.good());
    assert!(matches!(error, ImportError::CopyMod { ref name, .. } if name == "foremanexport_2.0.0"));
}

#[test]
fn import_task_reports_over_its_channel() {
    let setup = Setup::new("task");
    fs::remove_file(setup.mods().join("TestMod_1.0.0/graphics/plate.png")).unwrap();
    // The thread needs a runner that outlives the test body.
    let factorio: &'static FakeFactorio = Box::leak(Box::new(setup.good()));
    let task = spawn_import(setup.request.clone(), factorio);
    let mut percents = Vec::new();
    let result = loop {
        match task.events.recv().unwrap() {
            ImportEvent::Progress { percent, .. } => percents.push(percent),
            ImportEvent::ConfirmMissingIcons { reply, .. } => reply.send(true).unwrap(),
            ImportEvent::Finished(result) => break result,
        }
    };
    assert_eq!(result.unwrap().name, "My preset 2.0");
    assert_eq!(percents, [10, 20, 25, 30, 30]);
}
