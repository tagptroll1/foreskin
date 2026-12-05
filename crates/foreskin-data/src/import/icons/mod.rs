//! Builds the icons of an export from Factorio's graphics (`IconCacheProcessor.cs`).

mod compose;
mod sources;
mod zip;

use std::collections::HashMap;
use std::io::Cursor;

use image::{ImageFormat, RgbaImage};
use serde_json::Value;

pub use compose::{ComposedIcon, IconLayer, NO_TINT, compose_icon, scale_to_height};
pub use sources::ModSources;

use super::{CancelToken, ImportError};
use crate::icons::{IconEntry, IconError};
use crate::load::json;
use crate::model::NameMap;

/// The icon groups of the export and the size their icons are designed for, in cache order:
/// the first object naming an icon decides it.
const GROUPS: [(&str, i32); 7] = [
    ("technologies", 256),
    ("recipes", 32),
    ("items", 32),
    ("fluids", 32),
    ("entities", 64),
    ("groups", 64),
    ("qualities", 32),
];

/// Lowercase mod name -> version, from the preset data.
pub fn mod_set(data: &Value) -> NameMap<String> {
    let mut set = NameMap::default();
    for node in json::array(data, "mods") {
        if let (Some(name), Some(version)) = (json::string(node, "name"), json::string(node, "version")) {
            set.insert(name.to_lowercase(), version);
        }
    }
    set
}

/// The layers of one object's `icon_data`.
fn read_layers(icon_data: &Value, default_size: i32) -> Option<(IconLayer, Vec<IconLayer>)> {
    let main = json::string(icon_data, "icon");
    let base_size = json::int(icon_data, "icon_size").unwrap_or(32);
    // Integer division, as in C#.
    let default_scale = |size: i32| f64::from(default_size.checked_div(size).unwrap_or(0));

    let mut base = IconLayer::new(main.clone().unwrap_or_default(), base_size);
    if main.is_some() {
        base.scale = default_scale(base_size);
    }

    let mut layers = Vec::new();
    for node in json::array(icon_data, "icons") {
        let list = |key: &str, length: usize| {
            let array = json::get(node, key).and_then(Value::as_array);
            array.filter(|a| a.len() >= length)
        };
        let (Some(path), Some(shift), Some(tint)) = (json::string(node, "icon"), list("shift", 2), list("tint", 4))
        else {
            continue;
        };
        let mut layer = IconLayer::new(path, json::int(node, "icon_size").unwrap_or(base_size));
        layer.scale = json::double(node, "scale").unwrap_or_else(|| default_scale(layer.size));
        let offset = |at: usize| json::int_value(&shift[at]).unwrap_or_default();
        layer.offset = (offset(0), offset(1));
        let channel = |at: usize| tint[at].as_f64().unwrap_or_default();
        layer.set_tint(channel(0), channel(1), channel(2), channel(3));
        layers.push(layer);
    }

    (main.is_some() || !layers.is_empty()).then_some((base, layers))
}

fn encode_png(image: &RgbaImage) -> Result<Vec<u8>, IconError> {
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, ImageFormat::Png)?;
    Ok(bytes.into_inner())
}

/// Loads each source image once and counts those that cannot be loaded.
#[derive(Default)]
pub struct IconProcessor {
    sources: ModSources,
    /// Keyed by the normalised path; `None` for an image that failed.
    images: HashMap<String, Option<RgbaImage>>,
    total: usize,
    failed: usize,
}

impl IconProcessor {
    /// Images asked for.
    pub fn total_path_count(&self) -> usize {
        self.total
    }

    pub fn failed_path_count(&self) -> usize {
        self.failed
    }

    /// Finds the folder or zip of every mod. False if one is missing, or on cancel.
    pub fn prepare_mod_paths(
        &mut self,
        mods: &NameMap<String>,
        mods_dir: &std::path::Path,
        data_dir: &std::path::Path,
        cancel: &CancelToken,
    ) -> bool {
        self.images.clear();
        match ModSources::prepare(mods, mods_dir, data_dir, cancel) {
            Some(sources) => {
                self.sources = sources;
                true
            }
            None => false,
        }
    }

    /// Composes one icon from its layers, loading them from the mods.
    pub fn compose(&mut self, base: &IconLayer, layers: &[IconLayer], default_size: i32) -> ComposedIcon {
        compose_icon(base, layers, default_size, |path, size| self.load(path, size))
    }

    fn load(&mut self, path: &str, size: u32) -> Option<RgbaImage> {
        if path.is_empty() {
            return None;
        }
        let image = self.images.entry(sources::normalize(path)).or_insert_with(|| {
            self.total += 1;
            match self.sources.read(path) {
                Ok(image) => Some(image),
                Err(error) => {
                    self.failed += 1;
                    log::error!("IconCacheProcessor: failed to load icon {path}: {error}");
                    None
                }
            }
        });
        image.as_ref().map(|image| scale_to_height(image, size))
    }

    /// The icon cache of an export's icon data. `progress` runs from `start` to `end`.
    pub fn create_icons(
        &mut self,
        icon_data: &Value,
        start: i32,
        end: i32,
        cancel: &CancelToken,
        progress: &mut dyn FnMut(i32, &str),
    ) -> Result<HashMap<String, IconEntry>, ImportError> {
        self.total = 0;
        self.failed = 0;
        self.images.clear();

        let count = |key: &str| json::get(icon_data, key).and_then(Value::as_array).map_or(0, Vec::len);
        let total: i64 = GROUPS.iter().map(|&(key, _)| count(key) as i64).sum();

        progress(start, "Creating icons.");
        let mut counter: i64 = 0;
        let mut icons = HashMap::new();
        for (group, default_size) in GROUPS {
            for object in json::array(icon_data, group) {
                if cancel.is_cancelled() {
                    return Err(ImportError::Cancelled);
                }
                let percent = i64::from(start) + i64::from(end - start) * counter / total.max(1);
                counter += 1;
                progress(percent as i32, "");

                let Some(data) = json::get(object, "icon_data") else {
                    continue;
                };
                let Some(name) = json::string(object, "icon_name").filter(|n| !icons.contains_key(n)) else {
                    continue;
                };
                let Some((base, layers)) = read_layers(data, default_size) else {
                    continue;
                };
                let composed = self.compose(&base, &layers, default_size);
                let png = match &composed.image {
                    Some(image) => encode_png(image)?,
                    None => Vec::new(),
                };
                icons.insert(
                    name,
                    IconEntry {
                        png,
                        color: composed.color,
                    },
                );
            }
        }
        Ok(icons)
    }
}
