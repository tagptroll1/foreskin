//! Preset choice (`GetValidPresetsList`) and loading on a background thread (`DataReloadForm`).

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

use foreskin_data::load::{LoadOptions, Preset, load_preset, test_preset};
use foreskin_data::model::{DataCache, NameMap, PresetErrorPackage};
use foreskin_graph::save::ViewerDocument;

use crate::messages;

pub const DEFAULT_PRESET: &str = "Factorio 2.0 Vanilla";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub preset: Preset,
    /// Set when the current preset is gone and the default is used instead.
    pub notice: Option<String>,
}

/// The preset to load for the `current` setting. An error means the default preset is gone,
/// on which Foreman exits.
pub fn choose_preset(presets: &[Preset], current: &str) -> Result<Choice, &'static str> {
    let find = |name: &str| presets.iter().find(|p| p.name == name).cloned();
    let default = find(DEFAULT_PRESET).ok_or(messages::DEFAULT_PRESET_REMOVED)?;
    Ok(match find(current) {
        Some(preset) => Choice { preset, notice: None },
        None => Choice {
            preset: default,
            notice: Some(messages::preset_removed(current)),
        },
    })
}

/// What in a graph file the preset does not match, as log lines.
pub fn mismatches(errors: &PresetErrorPackage) -> Vec<String> {
    [
        ("missing mods", &errors.missing_mods),
        ("added mods", &errors.added_mods),
        ("wrong version mods", &errors.wrong_version_mods),
        ("missing items", &errors.missing_items),
        ("missing recipes", &errors.missing_recipes),
        ("incorrect recipes", &errors.incorrect_recipes),
        ("missing qualities", &errors.missing_qualities),
        ("missing plant processes", &errors.missing_planting),
        ("incorrect plant processes", &errors.incorrect_planting),
    ]
    .into_iter()
    .filter(|(_, names)| !names.is_empty())
    .map(|(what, names)| format!("{what}: {}", names.join(", ")))
    .collect()
}

/// Logs how `preset` differs from what the graph file was saved with. Choosing another preset
/// is the preset selection dialog's job.
fn log_mismatches(preset: &Preset, saved: &ViewerDocument) {
    let mut mods = NameMap::default();
    for (name, version) in &saved.included_mods {
        mods.insert(name.clone(), version.clone());
    }
    let qualities: Vec<String> = saved.graph.included_qualities.iter().map(|q| q.0.clone()).collect();
    let result = test_preset(
        preset,
        &mods,
        &saved.graph.included_items,
        &qualities,
        &saved.graph.included_recipes,
        &saved.graph.included_plant_processes,
    );
    match result {
        Ok(errors) => {
            for line in mismatches(&errors) {
                log::warn!("Preset '{}' does not match the graph file, {line}", preset.name);
            }
        }
        Err(error) => log::error!("Could not compare preset '{}': {error}", preset.name),
    }
}

enum Event {
    Progress(i32, String),
    Done(Box<Result<DataCache, String>>),
}

pub struct PresetLoad {
    preset_name: String,
    events: Receiver<Event>,
    percent: i32,
    status: String,
}

impl PresetLoad {
    /// Starts loading `preset`. `saved` is a graph file to compare it with; `wake` is called
    /// whenever there is something new to [`poll`](Self::poll).
    pub fn start(
        preset: Preset,
        filter_recipes: bool,
        saved: Option<ViewerDocument>,
        wake: impl Fn() + Send + 'static,
    ) -> Self {
        let (sender, events) = channel();
        let preset_name = preset.name.clone();
        thread::spawn(move || {
            if let Some(saved) = saved {
                log_mismatches(&preset, &saved);
            }
            let options = LoadOptions {
                load_icons: true,
                filter_recipes,
            };
            // A send only fails when the window is gone and nobody wants the result.
            let result = load_preset(&preset, options, |percent, status| {
                let _ = sender.send(Event::Progress(percent, status.to_string()));
                wake();
            })
            .map_err(|error| error.to_string());
            let _ = sender.send(Event::Done(Box::new(result)));
            wake();
        });
        Self {
            preset_name,
            events,
            percent: 0,
            status: String::new(),
        }
    }

    pub fn preset_name(&self) -> &str {
        &self.preset_name
    }

    pub fn percent(&self) -> i32 {
        self.percent
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    /// Takes in the progress so far; returns the result once the load has ended.
    pub fn poll(&mut self) -> Option<Result<DataCache, String>> {
        loop {
            match self.events.try_recv() {
                Ok(Event::Progress(percent, status)) => {
                    self.percent = percent;
                    self.status = status;
                }
                Ok(Event::Done(result)) => return Some(*result),
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => return Some(Err("the preset loader crashed".into())),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    fn wait(load: &mut PresetLoad) -> Result<DataCache, String> {
        let start = Instant::now();
        loop {
            if let Some(result) = load.poll() {
                return result;
            }
            assert!(start.elapsed() < Duration::from_secs(120), "the load hangs");
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn loads_vanilla_in_the_background() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/presets");
        let mut load = PresetLoad::start(Preset::new(DEFAULT_PRESET, dir), true, None, || {});
        let data = wait(&mut load).unwrap();
        assert_eq!(data.preset_name.as_deref(), Some(DEFAULT_PRESET));
        assert!(!data.icons.is_empty());
        assert!(load.percent() > 0);
    }

    #[test]
    fn a_broken_preset_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let mut load = PresetLoad::start(Preset::new("Nothing", dir.path()), true, None, || {});
        assert!(wait(&mut load).is_err());
    }

    #[test]
    fn preset_choice() {
        let preset = |name: &str| Preset::new(name, "/p");
        let all = [preset(DEFAULT_PRESET), preset("Mine")];

        let mine = choose_preset(&all, "Mine").unwrap();
        assert_eq!((mine.preset, mine.notice), (preset("Mine"), None));

        let gone = choose_preset(&all, "Gone").unwrap();
        assert_eq!(gone.preset, preset(DEFAULT_PRESET));
        assert_eq!(gone.notice, Some(messages::preset_removed("Gone")));

        assert_eq!(
            choose_preset(&[preset("Mine")], "Mine"),
            Err(messages::DEFAULT_PRESET_REMOVED)
        );
    }
}
