//! The preset import window (`PresetImportForm`): Factorio location, mods folder, preset name,
//! then a progress bar with a cancel button while Factorio runs.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, TryRecvError};

use eframe::egui::{self, Color32};
use foreskin_data::import::name::{self, NameStatus};
use foreskin_data::import::paths;
use foreskin_data::import::task::{ImportEvent, Task, spawn_import};
use foreskin_data::import::{ImportError, ImportRequest, MissingIcons, ProcessRunner};
use foreskin_data::load::Preset;

use super::PresetEnv;

/// `PresetNameTextBox.MaxLength`.
pub const NAME_MAX_LENGTH: usize = 40;
const DEFAULT_NAME: &str = "Factorio 2.0 Space Age";
const SIZE_WIDTH: f32 = 520.0;

const TOO_SHORT: Color32 = Color32::from_rgb(255, 228, 181);
const IN_USE: Color32 = Color32::from_rgb(255, 192, 203);
const FREE: Color32 = Color32::from_rgb(144, 238, 144);

/// What the window ends with.
pub enum ImportOutcome {
    /// The preset was written under this name.
    Imported(String),
    Cancelled,
}

/// What the settings window does with a finished import (`ImportPresetButton_Click`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterImport {
    /// The current preset was overwritten: reload it and confirm.
    Reload,
    /// Ask whether to switch to the new preset.
    AskSwitch,
}

pub fn after_import(current: &str, imported: &str) -> AfterImport {
    if current.to_uppercase() == imported.to_uppercase() {
        AfterImport::Reload
    } else {
        AfterImport::AskSwitch
    }
}

/// The name an imported preset is listed under.
pub fn listed_name(presets: &[Preset], imported: &str) -> String {
    resolve_name(imported, presets.iter().map(|p| p.name.as_str()))
}

/// Names differing only in case are one preset, but not one file on every system: the existing
/// spelling is used, an exact one first.
fn resolve_name<'a>(typed: &str, existing: impl Iterator<Item = &'a str>) -> String {
    let upper = typed.to_uppercase();
    let mut same = existing.filter(|n| n.to_uppercase() == upper).peekable();
    let first = same.peek().copied();
    same.find(|n| *n == typed).or(first).unwrap_or(typed).to_string()
}

pub const SWITCH_QUESTION: &str = "Preset import complete! Do you wish to switch to the new preset?";

/// What the form fields hold, and the checks the Import button makes on them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportForm {
    pub location: String,
    pub mods: String,
    name: String,
}

/// What the Import button does after the checks passed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    Start,
    /// A preset of that name exists: ask before overwriting.
    ConfirmOverwrite,
}

impl ImportForm {
    pub fn new(location: String) -> Self {
        Self {
            location,
            mods: String::new(),
            name: DEFAULT_NAME.to_string(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Takes in the typed text: unaccepted characters are dropped and it is cut to the box's
    /// length.
    pub fn set_name(&mut self, text: &str) {
        self.name = name::filter_preset_name(text).chars().take(NAME_MAX_LENGTH).collect();
    }

    pub fn status(&self, existing: &[String]) -> NameStatus {
        name::name_status(&self.name, existing.iter().map(String::as_str))
    }

    /// The order of `OKButton_Click`: the location has to exist, then the name is checked.
    pub fn check(&self, existing: &[String]) -> Result<Check, ImportError> {
        if !Path::new(&self.location).is_dir() {
            return Err(ImportError::InstallDirMissing);
        }
        let overwrite = name::check_preset_name(&self.name, existing.iter().map(String::as_str))?;
        if overwrite {
            Ok(Check::ConfirmOverwrite)
        } else {
            Ok(Check::Start)
        }
    }

    /// The request for an import; the mods folder is the typed one if any.
    pub fn request(&self, env: &PresetEnv, existing: &[String]) -> ImportRequest {
        let mods = self.mods.trim();
        ImportRequest {
            preset_name: resolve_name(&self.name, existing.iter().map(String::as_str)),
            install_path: PathBuf::from(&self.location),
            mods_path: (!mods.is_empty()).then(|| PathBuf::from(mods)),
            system: env.system.clone(),
            assets_dir: env.assets.clone(),
            presets_dir: env.presets_dir.clone(),
            work_dir: env.work_dir.clone(),
        }
    }
}

/// The progress bar: it only moves forward, and an empty status keeps the last text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Progress {
    pub percent: i32,
    pub status: String,
}

impl Progress {
    pub fn report(&mut self, percent: i32, status: &str) {
        self.percent = self.percent.max(percent);
        if !status.is_empty() {
            self.status = status.to_string();
        }
    }
}

enum Stage {
    Editing { confirm_overwrite: bool },
    Running(Running),
}

struct Running {
    task: Task<ImportEvent>,
    progress: Progress,
    /// Images were missing; the answer goes back to the import.
    icons: Option<(MissingIcons, Sender<bool>)>,
    cancelled: bool,
}

pub struct ImportWindow {
    env: PresetEnv,
    form: ImportForm,
    locations: Vec<PathBuf>,
    existing: Vec<String>,
    stage: Stage,
    notice: Option<String>,
}

impl ImportWindow {
    pub fn new(env: PresetEnv, presets: &[Preset]) -> Self {
        let locations = env.system.install_locations();
        let first = locations.first().map(|p| p.to_string_lossy().into_owned());
        Self {
            form: ImportForm::new(first.unwrap_or_default()),
            existing: presets.iter().map(|p| p.name.clone()).collect(),
            locations,
            env,
            stage: Stage::Editing {
                confirm_overwrite: false,
            },
            notice: None,
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Option<ImportOutcome> {
        if let Stage::Running(running) = &mut self.stage {
            let finished = poll(running);
            if let Some(result) = finished {
                self.stage = Stage::Editing {
                    confirm_overwrite: false,
                };
                match result {
                    Ok(preset) => return Some(ImportOutcome::Imported(preset.name)),
                    Err(ImportError::Cancelled) => return Some(ImportOutcome::Cancelled),
                    Err(error) => self.notice = error.user_message(),
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
        if let Some(text) = self.notice.clone() {
            let ok = egui::Modal::new(egui::Id::unique("import-notice")).show(ctx, |ui| {
                ui.set_max_width(420.0);
                ui.label(text);
                ui.button("OK").clicked()
            });
            if ok.inner || ok.should_close() {
                self.notice = None;
            }
            return None;
        }
        if matches!(self.stage, Stage::Running(_)) {
            self.show_running(ctx)
        } else if matches!(
            self.stage,
            Stage::Editing {
                confirm_overwrite: true
            }
        ) {
            self.show_overwrite(ctx)
        } else {
            self.show_form(ctx)
        }
    }

    fn show_form(&mut self, ctx: &egui::Context) -> Option<ImportOutcome> {
        let response = egui::Modal::new(egui::Id::unique("preset-import")).show(ctx, |ui| {
            ui.set_width(SIZE_WIDTH);
            ui.strong("Import Preset");
            ui.separator();
            self.location_group(ui);
            ui.group(|ui| {
                ui.set_width(ui.available_width());
                ui.strong("Factorio Settings:");
                ui.horizontal_wrapped(|ui| {
                    ui.strong("NOTE:");
                    ui.label("Language, Active Mods, and Mod options are to be set within Factorio!");
                });
            });
            self.mods_group(ui);
            self.name_group(ui);
            ui.horizontal(|ui| {
                let mut outcome = None;
                if ui.button("Import").clicked() {
                    self.import();
                }
                if ui.button("Cancel").clicked() {
                    outcome = Some(ImportOutcome::Cancelled);
                }
                outcome
            })
            .inner
        });
        let cancelled = response.should_close().then_some(ImportOutcome::Cancelled);
        response.inner.or(cancelled)
    }

    fn location_group(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.strong("Factorio Location:");
            ui.horizontal(|ui| {
                let edit = egui::TextEdit::singleline(&mut self.form.location);
                ui.add(edit.desired_width(340.0));
                egui::ComboBox::from_id_salt("import-locations")
                    .selected_text("Detected")
                    .show_ui(ui, |ui| {
                        for location in &self.locations {
                            let text = location.to_string_lossy();
                            let selected = self.form.location == text;
                            if ui.selectable_label(selected, text.as_ref()).clicked() {
                                self.form.location = text.into_owned();
                            }
                        }
                    });
                if ui.button("Browse...").clicked() {
                    self.browse_install();
                }
            });
        });
    }

    fn mods_group(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.strong("Mod Folder Location (leave blank for auto-detect):");
            ui.horizontal(|ui| {
                let edit = egui::TextEdit::singleline(&mut self.form.mods);
                ui.add(edit.desired_width(400.0));
                if ui.button("Browse...").clicked() {
                    self.browse_mods();
                }
            });
        });
    }

    fn name_group(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.strong("Preset Name:");
            let color = match self.form.status(&self.existing) {
                NameStatus::TooShort => TOO_SHORT,
                NameStatus::InUse => IN_USE,
                NameStatus::Free => FREE,
            };
            let mut text = self.form.name().to_string();
            let edit = egui::TextEdit::singleline(&mut text)
                .background_color(color)
                .text_color(Color32::BLACK)
                .desired_width(300.0);
            if ui.add(edit).changed() {
                self.form.set_name(&text);
            }
            let min = name::MIN_LENGTH;
            ui.label(format!("{min}-{NAME_MAX_LENGTH} characters: letters, numbers,"));
            ui.label("brackets, dash or underscore.");
        });
    }

    fn browse_install(&mut self) {
        let mut dialog = rfd::FileDialog::new();
        if Path::new(&self.form.location).is_dir() {
            dialog = dialog.set_directory(&self.form.location);
        }
        let Some(selected) = dialog.pick_folder() else {
            return;
        };
        match paths::normalize_install_path(self.env.system.platform, &selected) {
            Some(root) => self.form.location = root.to_string_lossy().into_owned(),
            None => self.notice = Some(paths::NOT_AN_INSTALL_MESSAGE.to_string()),
        }
    }

    fn browse_mods(&mut self) {
        let mut dialog = rfd::FileDialog::new();
        if Path::new(&self.form.mods).is_dir() {
            dialog = dialog.set_directory(&self.form.mods);
        }
        let Some(selected) = dialog.pick_folder() else {
            return;
        };
        if paths::is_mods_dir(&selected) {
            self.form.mods = selected.to_string_lossy().into_owned();
        } else {
            self.notice = Some(paths::NOT_A_MODS_FOLDER_MESSAGE.to_string());
        }
    }

    /// The Import button.
    fn import(&mut self) {
        match self.form.check(&self.existing) {
            Ok(Check::Start) => self.start(),
            Ok(Check::ConfirmOverwrite) => {
                self.stage = Stage::Editing {
                    confirm_overwrite: true,
                };
            }
            Err(error) => self.notice = Some(error.to_string()),
        }
    }

    /// Apart from `start` so that tests can see it without running Factorio.
    fn request(&self) -> ImportRequest {
        self.form.request(&self.env, &self.existing)
    }

    fn start(&mut self) {
        let task = spawn_import(self.request(), ProcessRunner);
        self.stage = Stage::Running(Running {
            task,
            progress: Progress::default(),
            icons: None,
            cancelled: false,
        });
    }

    fn show_overwrite(&mut self, ctx: &egui::Context) -> Option<ImportOutcome> {
        let answer = egui::Modal::new(egui::Id::unique("import-overwrite")).show(ctx, |ui| {
            ui.set_max_width(420.0);
            ui.strong(name::OVERWRITE_TITLE);
            ui.label(name::OVERWRITE_MESSAGE);
            ui.horizontal(|ui| {
                let yes = ui.button("Yes").clicked().then_some(true);
                yes.or_else(|| ui.button("No").clicked().then_some(false))
            })
            .inner
        });
        match answer.inner {
            Some(true) => self.start(),
            Some(false) => {
                self.stage = Stage::Editing {
                    confirm_overwrite: false,
                };
            }
            None => {}
        }
        None
    }

    fn show_running(&mut self, ctx: &egui::Context) -> Option<ImportOutcome> {
        let Stage::Running(running) = &mut self.stage else {
            return None;
        };
        egui::Modal::new(egui::Id::unique("import-progress")).show(ctx, |ui| {
            ui.set_width(SIZE_WIDTH);
            ui.strong("Import Preset");
            let fraction = running.progress.percent as f32 / 100.0;
            ui.add(egui::ProgressBar::new(fraction).show_percentage());
            ui.label(&running.progress.status);
            if let Some((missing, reply)) = &running.icons {
                ui.separator();
                ui.strong(MissingIcons::TITLE);
                ui.label(missing.message());
                let answer = ui.horizontal(|ui| {
                    let yes = ui.button("Yes").clicked().then_some(true);
                    yes.or_else(|| ui.button("No").clicked().then_some(false))
                });
                if let Some(keep) = answer.inner {
                    // The import went on without waiting if the task is gone.
                    let _ = reply.send(keep);
                    running.icons = None;
                }
            } else if !running.cancelled && ui.button("Cancel").clicked() {
                running.task.cancel();
                running.cancelled = true;
            }
        });
        None
    }
}

/// Takes in what the import reported; the result once it has finished.
fn poll(running: &mut Running) -> Option<Result<Preset, ImportError>> {
    loop {
        match running.task.events.try_recv() {
            Ok(ImportEvent::Progress { percent, status }) => running.progress.report(percent, &status),
            Ok(ImportEvent::ConfirmMissingIcons { missing, reply }) => running.icons = Some((missing, reply)),
            Ok(ImportEvent::Finished(result)) => return Some(result),
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => return Some(Err(ImportError::Cancelled)),
        }
    }
}

#[cfg(test)]
mod tests {
    use foreskin_data::import::name::DEFAULT_PRESET;

    use super::*;

    fn existing() -> Vec<String> {
        vec![DEFAULT_PRESET.to_string(), "My Preset".to_string()]
    }

    fn form_in(dir: &Path, name: &str) -> ImportForm {
        let mut form = ImportForm::new(dir.to_string_lossy().into_owned());
        form.set_name(name);
        form
    }

    #[test]
    fn importing_over_the_current_preset_reloads_it() {
        assert_eq!(after_import("My Preset", "my preset"), AfterImport::Reload);
        assert_eq!(after_import("Other", "my preset"), AfterImport::AskSwitch);
    }

    #[test]
    fn an_overwritten_preset_keeps_its_listed_name() {
        let presets = [Preset::new("My Preset", "/p")];
        assert_eq!(listed_name(&presets, "my preset"), "My Preset");
        assert_eq!(listed_name(&presets, "Other One"), "Other One");
    }

    #[test]
    fn name_input_is_filtered_and_cut() {
        let mut form = ImportForm::new(String::new());
        form.set_name("a/b:c*d?e (1)-x_y.z");
        assert_eq!(form.name(), "abcde (1)-x_y.z");
        form.set_name(&"n".repeat(60));
        assert_eq!(form.name().len(), NAME_MAX_LENGTH);
    }

    #[test]
    fn name_colours_follow_length_and_use() {
        let existing = existing();
        let status = |name: &str| form_in(Path::new("."), name).status(&existing);
        assert_eq!(status("four"), NameStatus::TooShort);
        assert_eq!(status("My PRESET"), NameStatus::InUse);
        assert_eq!(status("Brand new"), NameStatus::Free);
    }

    #[test]
    fn the_location_is_checked_before_the_name() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("nope");
        let form = form_in(&missing, "x");
        assert!(matches!(form.check(&existing()), Err(ImportError::InstallDirMissing)));
    }

    #[test]
    fn name_rules_of_the_import_button() {
        let dir = tempfile::tempdir().unwrap();
        let check = |name: &str| form_in(dir.path(), name).check(&existing());
        assert!(matches!(check("four"), Err(ImportError::NameTooShort)));
        assert!(matches!(
            check("factorio 2.0 VANILLA"),
            Err(ImportError::DefaultPresetName)
        ));
        assert_eq!(check("my preset").unwrap(), Check::ConfirmOverwrite);
        assert_eq!(check("Brand new").unwrap(), Check::Start);
    }

    #[test]
    fn progress_only_moves_forward_and_keeps_the_text() {
        let mut progress = Progress::default();
        progress.report(10, "Running Factorio");
        progress.report(5, "");
        assert_eq!(progress.percent, 10);
        assert_eq!(progress.status, "Running Factorio");
        progress.report(25, "Processing mod files.");
        assert_eq!(progress.percent, 25);
        assert_eq!(progress.status, "Processing mod files.");
    }

    #[test]
    fn a_blank_mods_folder_is_auto_detected() {
        let env = PresetEnv::for_tests();
        let mut form = ImportForm::new("/factorio".into());
        assert_eq!(form.request(&env, &[]).mods_path, None);
        form.mods = " /mods ".into();
        assert_eq!(form.request(&env, &[]).mods_path, Some(PathBuf::from("/mods")));
        assert_eq!(form.request(&env, &[]).install_path, PathBuf::from("/factorio"));
    }

    #[test]
    fn a_name_differing_in_case_writes_the_existing_preset() {
        let env = PresetEnv::for_tests();
        let name = |typed: &str| form_in(Path::new("."), typed).request(&env, &existing()).preset_name;
        assert_eq!(name("my preset"), "My Preset");
        assert_eq!(name("brand NEW"), "brand NEW");
    }

    #[test]
    fn the_window_requests_the_listed_spelling() {
        let presets = [Preset::new("My Preset", "/p")];
        let mut window = ImportWindow::new(PresetEnv::for_tests(), &presets);
        window.form.set_name("my preset");
        assert_eq!(window.request().preset_name, "My Preset");
    }

    #[test]
    fn an_exact_name_wins_over_other_case_variants() {
        let env = PresetEnv::for_tests();
        let names = ["My Preset".to_string(), "my preset".to_string()];
        let presets = [Preset::new("My Preset", "/p"), Preset::new("my preset", "/q")];
        let name = |typed: &str| form_in(Path::new("."), typed).request(&env, &names).preset_name;
        assert_eq!(name("my preset"), "my preset");
        assert_eq!(listed_name(&presets, "my preset"), "my preset");
        assert_eq!(name("MY PRESET"), "My Preset");
        assert_eq!(listed_name(&presets, "MY PRESET"), "My Preset");
    }
}
