//! Server state: at most one open graph and the data of one preset kept for the next graph,
//! as loading a preset is the slow part.

use std::time::Instant;

use foreskin_app::document::Document;
use foreskin_app::loading::choose_preset;
use foreskin_app::settings::store::Settings;
use foreskin_data::load::{LoadOptions, Preset, load_preset};
use foreskin_data::model::DataCache;
use serde_json::{Map, Value};

use crate::args::Args;
use crate::perf::Stats;
use crate::tools;

/// A tool's payload, or the message of an `isError` result.
pub(crate) type ToolResult = Result<Value, String>;

pub(crate) struct OpenGraph {
    pub document: Document,
    pub preset: String,
    /// Nothing changed the data since it was loaded. Opening or importing a file adds objects
    /// to it and sets what is enabled, so only pristine data is reused for a new graph.
    pub pristine: bool,
}

/// Loaded data no graph uses.
struct Spare {
    preset: String,
    data: DataCache,
}

pub struct Server {
    presets: Vec<Preset>,
    pub(crate) settings: Settings,
    spare: Option<Spare>,
    pub(crate) graph: Option<OpenGraph>,
    pub(crate) stats: Stats,
}

impl Server {
    /// `presets` as listed by `foreskin_app::paths`; `settings` are the app's, never written.
    pub fn new(presets: Vec<Preset>, settings: Settings) -> Self {
        Self {
            presets,
            settings,
            spare: None,
            graph: None,
            stats: Stats::default(),
        }
    }

    /// Runs a tool; `None` if there is no tool of that name.
    pub fn call_tool(&mut self, name: &str, arguments: &Map<String, Value>) -> Option<Result<Value, String>> {
        let start = Instant::now();
        let result = tools::call(self, name, Args(arguments))?;
        self.stats.record(name, start.elapsed());
        if let Err(error) = &result {
            log::warn!("Tool {name} failed: {error}");
        }
        Some(result)
    }

    pub(crate) fn presets(&self) -> &[Preset] {
        &self.presets
    }

    pub(crate) fn graph(&self) -> Result<&OpenGraph, String> {
        self.graph.as_ref().ok_or_else(no_graph)
    }

    pub(crate) fn graph_mut(&mut self) -> Result<&mut OpenGraph, String> {
        self.graph.as_mut().ok_or_else(no_graph)
    }

    /// The preset of that name; without one the settings' current preset (the default one,
    /// with a notice, if it is gone), as the app picks it.
    pub(crate) fn find_preset(&self, name: Option<&str>) -> Result<(Preset, Option<String>), String> {
        let Some(name) = name else {
            let choice = choose_preset(&self.presets, &self.settings.current_preset_name)?;
            return Ok((choice.preset, choice.notice));
        };
        if let Some(preset) = self.presets.iter().find(|preset| preset.name == name) {
            return Ok((preset.clone(), None));
        }
        let names: Vec<&str> = self.presets.iter().map(|preset| preset.name.as_str()).collect();
        Err(format!("Unknown preset '{name}'. Available: {}", names.join(", ")))
    }

    /// The data of `preset` for a graph that replaces the open one and cannot fail: a pristine
    /// open graph of that preset is dropped for its data.
    pub(crate) fn data_for(&mut self, preset: &Preset) -> Result<DataCache, String> {
        if let Some(open) = self.graph.take_if(|open| open.pristine && open.preset == preset.name) {
            self.keep_data(open);
        }
        self.data_beside_graph(preset)
    }

    /// The data of `preset`: kept data if it is that preset's, else a fresh load (no icons:
    /// nothing here draws). Leaves the open graph alone, for a caller that can still fail.
    pub(crate) fn data_beside_graph(&mut self, preset: &Preset) -> Result<DataCache, String> {
        if let Some(spare) = self.spare.take_if(|spare| spare.preset == preset.name) {
            return Ok(spare.data);
        }
        let start = Instant::now();
        let options = LoadOptions {
            load_icons: false,
            filter_recipes: self.settings.use_recipe_bw_filters,
        };
        let data = load_preset(preset, options, |_, _| {})
            .map_err(|error| format!("Could not load preset '{}': {error}", preset.name))?;
        self.stats.preset_loaded(&preset.name, start.elapsed());
        Ok(data)
    }

    /// Makes `open` the open graph; the data of the old one is kept if it can be reused.
    pub(crate) fn install(&mut self, open: OpenGraph) {
        if let Some(old) = self.graph.replace(open) {
            self.keep_data(old);
        }
    }

    fn keep_data(&mut self, mut old: OpenGraph) {
        if !old.pristine {
            return;
        }
        // The graph goes away, so its data can be taken out from under it.
        if let Some(data) = old.document.session_mut().data_mut() {
            let data = std::mem::replace(data, DataCache::new(true));
            self.spare = Some(Spare {
                preset: old.preset,
                data,
            });
        }
    }
}

fn no_graph() -> String {
    "No graph is open. Call new_graph or open_graph first.".into()
}
