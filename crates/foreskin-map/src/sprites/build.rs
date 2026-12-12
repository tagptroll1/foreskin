//! Makes the sprites of a mod set from the exported definitions.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use foreskin_data::import::CancelToken;
use foreskin_data::import::icons::ModSources;
use foreskin_data::model::NameMap;

use super::compose::Images;
use super::{SpriteSet, parse_definitions, plan};

/// Cuts the sprites of every entity in `definitions` (the text of `sprites.jsonl`) out of the
/// mods in `mods_dir` and the game's `data_dir`. An entity that cannot be pictured has no
/// sprite; if the mods cannot be found, none has. `None` only on cancel. `progress` gets the
/// done fraction, at most about a hundred times, the last being 1.0.
pub fn build(
    definitions: &str,
    mods: &BTreeMap<String, String>,
    mods_dir: &Path,
    data_dir: &Path,
    cancel: &CancelToken,
    progress: &dyn Fn(f32),
) -> Option<SpriteSet> {
    let mut names = NameMap::default();
    for (name, version) in mods {
        names.insert(name.to_lowercase(), version.clone());
    }
    let mut set = SpriteSet::default();
    let Some(sources) = ModSources::prepare(&names, mods_dir, data_dir, cancel) else {
        if cancel.is_cancelled() {
            return None;
        }
        log::error!("No sprites: not every mod was found in {}.", mods_dir.display());
        return Some(set);
    };
    let mut images = Images::new(sources);
    let definitions = parse_definitions(definitions);
    let total = definitions.len();
    // Rounded up so that there are never more than a hundred steps.
    let step = total.div_ceil(100).max(1);
    for (index, definition) in definitions.into_iter().enumerate() {
        if index > 0 && index % step == 0 {
            progress(index as f32 / total as f32);
        }
        if cancel.is_cancelled() {
            return None;
        }
        let variants = plan(&definition);
        let mut problem = variants
            .is_empty()
            .then(|| "no picture is defined that is understood".to_string());
        // Directions often share a picture.
        let mut made = HashMap::new();
        for (variant, layers) in variants {
            let image = made.entry(format!("{layers:?}")).or_insert_with(|| {
                images
                    .compose(&layers)
                    .map(|image| set.add_image(image))
                    .map_err(|error| problem = Some(error))
                    .ok()
            });
            if let Some(image) = *image {
                set.insert(&definition.name, variant, image);
            }
        }
        if let Some(problem) = problem {
            log::warn!("Incomplete or no sprite for {}: {problem}", definition.name);
        }
    }
    progress(1.0);
    Some(set)
}
