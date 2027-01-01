//! The import itself (`PresetImportForm.ProcessPreset`).

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::export::{Export, parse_export};
use super::icons::{IconProcessor, mod_set};
use super::mods::{self, EXPORT_MOD, EXPORT_MOD_FILES};
use super::paths::{self, SystemPaths};
use super::runner::{self, CancelToken, FactorioRunner, RunResult, TEMP_SAVE};
use super::{ImportError, MissingIcons, Phase};
use crate::icons::IconEntry;
use crate::load::Preset;

/// Written to the work directory when the export fails.
pub const FAILURE_LOG: &str = "errorExporting.json";

#[derive(Debug, Clone)]
pub struct ImportRequest {
    pub preset_name: String,
    /// The Factorio location as typed or chosen.
    pub install_path: PathBuf,
    /// Manually chosen mods folder; used if it has a `mod-list.json`.
    pub mods_path: Option<PathBuf>,
    pub system: SystemPaths,
    /// Bundled assets: `mods/` and `baseCustom.json`.
    pub assets_dir: PathBuf,
    /// The user presets directory.
    pub presets_dir: PathBuf,
    /// Writable directory for the temporary save and the failure log.
    pub work_dir: PathBuf,
}

/// The UI side of a running import.
pub trait ImportObserver {
    /// A percentage, and a status text unless it is unchanged (empty).
    fn progress(&mut self, percent: i32, status: &str);

    /// Whether to keep the preset although images are missing.
    fn confirm_missing_icons(&mut self, missing: MissingIcons) -> bool;
}

/// Undoes what the import left in the mods folder and the work directory, however it ends.
struct Cleanup<'a> {
    mods: &'a Path,
    mod_folder: &'a str,
    temp_save: PathBuf,
}

impl Drop for Cleanup<'_> {
    fn drop(&mut self) {
        let report = |what: &str, result: io::Result<()>| {
            if let Err(error) = result {
                log::error!("Preset import cleanup: {what}: {error}");
            }
        };
        report("mod-list.json", mods::set_mod_state(self.mods, EXPORT_MOD, false, true));
        report("export mod", mods::remove_mod_folder(self.mods, self.mod_folder));
        report("temporary save", remove_file_if_present(&self.temp_save));
    }
}

fn remove_file_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn mods_error(source: io::Error) -> ImportError {
    if source.kind() == io::ErrorKind::PermissionDenied {
        ImportError::ModsFolderDenied(source)
    } else {
        ImportError::ModsFolder(source)
    }
}

fn check_cancel(cancel: &CancelToken) -> Result<(), ImportError> {
    if cancel.is_cancelled() {
        Err(ImportError::Cancelled)
    } else {
        Ok(())
    }
}

/// Imports a preset. The name should already have passed
/// [`check_preset_name`](super::name::check_preset_name).
pub fn import_preset(
    request: &ImportRequest,
    runner: &dyn FactorioRunner,
    cancel: &CancelToken,
    observer: &mut dyn ImportObserver,
) -> Result<Preset, ImportError> {
    let platform = request.system.platform;
    let install = paths::resolve_install_path(platform, &request.install_path)?;
    // Factorio runs in the work directory, so the paths handed to it must be absolute.
    let install = std::path::absolute(&install).map_err(ImportError::io(&install))?;
    let version = paths::validate_install(platform, &install)?;
    let mods = paths::mods_dir(&request.system, &install, request.mods_path.as_deref())?;
    let mods = std::path::absolute(&mods).map_err(mods_error)?;
    let mod_folder = version.bundled_mod_name(EXPORT_MOD);

    fs::create_dir_all(&request.work_dir).map_err(ImportError::io(&request.work_dir))?;
    fs::create_dir_all(&mods).map_err(mods_error)?;
    mods::remove_mod_folder(&mods, &mod_folder).map_err(mods_error)?;
    let temp_save = request.work_dir.join(TEMP_SAVE);
    // A stale save must not pass for the one `--create` is about to make.
    remove_file_if_present(&temp_save).map_err(ImportError::io(&temp_save))?;
    let cleanup = Cleanup {
        mods: &mods,
        mod_folder: &mod_folder,
        temp_save,
    };
    let run = Run {
        exe: paths::executable_path(platform, &install),
        request,
        runner,
        cancel,
    };

    observer.progress(10, "Running Factorio - creating test save.");
    let create = run.factorio(&runner::create_save_args(&mods))?;
    run.check(&create, Phase::CreateSave)?;
    if !cleanup.temp_save.is_file() {
        log::error!(
            "Foreskin preset export: temp-save.zip missing after --create (exit code {}).",
            create.exit_code
        );
        run.write_failure_log(&create.output);
        return Err(ImportError::NoTestSave {
            exit_code: create.exit_code,
        });
    }

    mods::set_mod_state(&mods, EXPORT_MOD, true, false).map_err(mods_error)?;
    mods::copy_bundled_mod(&request.assets_dir, &mod_folder, &mods, &EXPORT_MOD_FILES)
        .and_then(|()| mods::set_factorio_version(&mods.join(&mod_folder), version))
        .map_err(|source| {
            let name = mod_folder.clone();
            if source.kind() == io::ErrorKind::PermissionDenied {
                ImportError::CopyModDenied { name, source }
            } else {
                ImportError::CopyMod { name, source }
            }
        })?;

    observer.progress(20, "Running Factorio - foreman export scripts.");
    let export = run.factorio(&runner::export_args(&mods))?;
    run.check(&export, Phase::Export)?;

    observer.progress(25, "Processing mod files.");
    let parsed = parse_export(&export.output).inspect_err(|error| {
        log::error!("Foreskin export failed partway: {error:?}. Consult {FAILURE_LOG} for the full output.");
        run.write_failure_log(&export.output);
    })?;

    // Nothing is written before the icons are done: an existing preset must survive a cancel or a "No".
    let icons = build_icons(&parsed, &mods, &install.join("data"), cancel, observer)?;
    check_cancel(cancel)?;
    let preset = Preset::new(&request.preset_name, &request.presets_dir);
    write_preset(request, &preset, &parsed, &icons)?;
    Ok(preset)
}

struct Run<'a> {
    exe: PathBuf,
    request: &'a ImportRequest,
    runner: &'a dyn FactorioRunner,
    cancel: &'a CancelToken,
}

impl Run<'_> {
    fn factorio(&self, args: &[OsString]) -> Result<RunResult, ImportError> {
        let result = self.runner.run(&self.exe, args, &self.request.work_dir, self.cancel);
        let result = result.map_err(|source| ImportError::Launch {
            path: self.exe.clone(),
            source,
        })?;
        if result.cancelled {
            Err(ImportError::Cancelled)
        } else {
            Ok(result)
        }
    }

    fn check(&self, result: &RunResult, phase: Phase) -> Result<(), ImportError> {
        if runner::is_another_instance_running(&result.output) {
            return Err(ImportError::AnotherInstance);
        }
        if result.crashed {
            log::error!(
                "Foreskin preset export: Factorio crash during {phase} (exit code {}).",
                result.exit_code
            );
            self.write_failure_log(&result.output);
            return Err(ImportError::Crashed {
                phase,
                exit_code: result.exit_code,
            });
        }
        Ok(())
    }

    fn write_failure_log(&self, output: &str) {
        let path = self.request.work_dir.join(FAILURE_LOG);
        if let Err(error) = fs::write(&path, output) {
            log::error!("Could not write {}: {error}", path.display());
        }
    }
}

/// Writes `<name>.dat`, `<name>.pjson` and a fresh `<name>.json` of custom overrides.
fn write_preset(
    request: &ImportRequest,
    preset: &Preset,
    export: &Export,
    icons: &HashMap<String, IconEntry>,
) -> Result<(), ImportError> {
    // What can fail without touching the preset comes first.
    let text = serde_json::to_string_pretty::<Value>(&export.data).map_err(|e| ImportError::Parse(e.to_string()))?;
    let base = request.assets_dir.join("baseCustom.json");
    let custom = fs::read(&base).map_err(ImportError::io(base))?;
    fs::create_dir_all(&preset.dir).map_err(ImportError::io(&preset.dir))?;

    // The cache goes first: it checks its limits before it creates the file.
    crate::icons::write_foic(preset.icon_cache_path(), icons, crate::icons::DEFAULT_COMPRESSION_LEVEL)?;
    let data_path = preset.dir.join(format!("{}.pjson", preset.name));
    fs::write(&data_path, text).map_err(ImportError::io(data_path))?;
    let path = preset.custom_path();
    fs::write(&path, custom).map_err(ImportError::io(path))
}

/// Builds the icon cache in memory, percentages 30 to 100, and has missing images confirmed.
fn build_icons(
    export: &Export,
    mods: &Path,
    data_dir: &Path,
    cancel: &CancelToken,
    observer: &mut dyn ImportObserver,
) -> Result<HashMap<String, IconEntry>, ImportError> {
    let mut processor = IconProcessor::default();
    if !processor.prepare_mod_paths(&mod_set(&export.data), mods, data_dir, cancel) {
        check_cancel(cancel)?;
        log::error!(
            "Mod parsing failed - the list of mods provided could not be mapped to the existing mod folders & zip files."
        );
        return Err(ImportError::ModInconsistency);
    }
    let icons = processor.create_icons(&export.icons, 30, 100, cancel, &mut |percent, status| {
        observer.progress(percent, status);
    })?;
    // A cancelled import must not go on to ask about missing images.
    check_cancel(cancel)?;

    if processor.failed_path_count() > 0 {
        let missing = MissingIcons {
            failed: processor.failed_path_count(),
            total: processor.total_path_count(),
        };
        log::error!(
            "{}/{} images were not found while processing icons.",
            missing.failed,
            missing.total
        );
        if !observer.confirm_missing_icons(missing) {
            return Err(ImportError::MissingIconsDeclined);
        }
    }
    Ok(icons)
}
