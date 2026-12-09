//! Enabling objects from a Factorio save file (`SavefileLoadForm`).

use std::time::Duration;

use eframe::egui;
use foreskin_data::enabled::EnabledSet;
use foreskin_data::import::savefile::{
    MISMATCH_TITLE, SaveReadContext, SaveReadError, default_save_location, mod_mismatch_message,
};
use foreskin_data::import::task::{Task, spawn_save_read};
use foreskin_data::model::{DataCache, SaveFileInfo};

use super::PresetEnv;

type ReadResult = Result<SaveFileInfo, SaveReadError>;

/// What the window ends with.
pub enum SaveOutcome {
    /// The objects the save enables; they replace the enabled ones.
    Enabled(Box<EnabledSet>),
    /// The read failed; tell the user.
    Failed(String),
    Cancelled,
}

enum Stage {
    Reading(Task<ReadResult>),
    /// The mods differ from the preset's; the user decides.
    Confirm(Box<SaveFileInfo>, String),
}

pub struct SaveReadWindow {
    stage: Stage,
    /// The folder of the chosen save (`LastSaveFileLocation`).
    directory: Option<String>,
}

/// The question to ask before using a save whose mods differ from the preset's.
pub fn mismatch_question(data: &DataCache, info: &SaveFileInfo) -> Option<String> {
    mod_mismatch_message(data.included_mods(), &info.mods)
}

/// What `ProcessSaveData` enables for the save.
pub fn enabled_from_save(data: &DataCache, info: &SaveFileInfo) -> EnabledSet {
    EnabledSet::from_save_recipes(data, &info.recipes)
}

impl SaveReadWindow {
    /// Asks for the save file and starts reading it; `None` if no file was chosen.
    pub fn start(env: &PresetEnv, ctx: &egui::Context) -> Option<Self> {
        let mut dialog = rfd::FileDialog::new().add_filter("factorio saves (*.zip)", &["zip"]);
        let last = env.last_save_location.as_deref();
        if let Some(dir) = default_save_location(&env.system, last) {
            dialog = dialog.set_directory(dir);
        }
        let file = dialog.pick_file()?;
        let directory = file.parent().map(|p| p.to_string_lossy().into_owned());
        let context = SaveReadContext {
            system: env.system.clone(),
            assets_dir: env.assets.clone(),
            work_dir: env.work_dir.clone(),
        };
        let task = spawn_save_read(file, context, foreskin_data::import::ProcessRunner);
        ctx.request_repaint();
        Some(Self {
            stage: Stage::Reading(task),
            directory,
        })
    }

    /// The folder to remember once the save was read.
    pub fn directory(&self) -> Option<&str> {
        self.directory.as_deref()
    }

    pub fn show(&mut self, ctx: &egui::Context, data: &DataCache) -> Option<SaveOutcome> {
        match &mut self.stage {
            Stage::Reading(task) => {
                let result = task.events.try_recv();
                let cancelled = egui::Modal::new(egui::Id::unique("save-read"))
                    .show(ctx, |ui| {
                        ui.set_width(300.0);
                        ui.strong("Loading Factorio Save");
                        ui.label("Please wait... Running Factorio");
                        ui.add(egui::ProgressBar::new(0.0).animate(true));
                        ui.button("Cancel").clicked()
                    })
                    .inner;
                if cancelled {
                    task.cancel();
                    return Some(SaveOutcome::Cancelled);
                }
                match result {
                    Ok(Ok(info)) => match mismatch_question(data, &info) {
                        Some(text) => self.stage = Stage::Confirm(Box::new(info), text),
                        None => return Some(SaveOutcome::Enabled(Box::new(enabled_from_save(data, &info)))),
                    },
                    Ok(Err(error)) => {
                        return Some(error.user_message().map_or(SaveOutcome::Cancelled, SaveOutcome::Failed));
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        ctx.request_repaint_after(Duration::from_millis(100));
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => return Some(SaveOutcome::Cancelled),
                }
                None
            }
            Stage::Confirm(info, text) => {
                let answer = egui::Modal::new(egui::Id::unique("save-mismatch"))
                    .show(ctx, |ui| {
                        ui.set_max_width(420.0);
                        ui.strong(MISMATCH_TITLE);
                        ui.label(text.as_str());
                        ui.horizontal(|ui| {
                            let ok = ui.button("OK").clicked().then_some(true);
                            ok.or_else(|| ui.button("Cancel").clicked().then_some(false))
                        })
                        .inner
                    })
                    .inner;
                match answer {
                    Some(true) => Some(SaveOutcome::Enabled(Box::new(enabled_from_save(data, info)))),
                    Some(false) => Some(SaveOutcome::Cancelled),
                    None => None,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use foreskin_data::enabled::EnabledObject;
    use foreskin_data::model::{NameMap, Recipe, Subgroup};

    use super::*;

    #[test]
    fn matching_mods_ask_nothing() {
        let data = DataCache::new(true);
        let info = SaveFileInfo::default();
        assert_eq!(mismatch_question(&data, &info), None);
    }

    #[test]
    fn an_added_mod_asks() {
        let data = DataCache::new(true);
        let mut mods = NameMap::default();
        mods.insert("extra".to_string(), "1.0.0".to_string());
        let info = SaveFileInfo {
            mods,
            ..SaveFileInfo::default()
        };
        let text = mismatch_question(&data, &info).unwrap();
        assert!(text.contains("\nAdded Mods: extra"));
    }

    #[test]
    fn a_save_enables_its_recipes_with_the_player_assembler() {
        let data = DataCache::new(true);
        let set = enabled_from_save(&data, &SaveFileInfo::default());
        assert!(!set.is_empty(), "the player assembler is always enabled");
    }

    #[test]
    fn the_save_decides_which_recipes_are_enabled() {
        let mut data = DataCache::new(true);
        let subgroup = data.insert_subgroup(Subgroup::new("test", "a"));
        let on = data.insert_recipe(Recipe::new("on", "on", subgroup, "a"));
        let off = data.insert_recipe(Recipe::new("off", "off", subgroup, "a"));
        let mut recipes = NameMap::default();
        recipes.insert("on".to_string(), true);
        recipes.insert("off".to_string(), false);
        let info = SaveFileInfo {
            recipes,
            ..SaveFileInfo::default()
        };
        let set = enabled_from_save(&data, &info);
        assert!(set.contains(EnabledObject::Recipe(on)));
        assert!(!set.contains(EnabledObject::Recipe(off)));
    }
}
