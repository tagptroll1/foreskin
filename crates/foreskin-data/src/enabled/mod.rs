//! Which objects the user has enabled: the logic behind the settings dialog
//! (`SettingsForm.cs`, `SciencePacksLoadForm.cs`, `SavefileLoadForm.cs`, `MainForm.cs`).
//!
//! The dialog edits an [`EnabledSet`] seeded from the cache and writes it back on confirm.

mod icon_index;
mod list;
mod research;

#[cfg(test)]
mod tests;

use std::collections::HashSet;

pub use icon_index::EnabledObjectsIconIndex;
pub use list::{ObjectList, listed_objects};
pub use research::SciencePackSelection;

use crate::model::{DataCache, DataObject, EntityId, ModuleId, ObjectBase, QualityId, RecipeId};

/// An object the user can switch on or off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EnabledObject {
    Recipe(RecipeId),
    Assembler(EntityId),
    Beacon(EntityId),
    Module(ModuleId),
    Quality(QualityId),
}

impl EnabledObject {
    pub fn base(self, cache: &DataCache) -> &ObjectBase {
        match self {
            Self::Recipe(id) => cache[id].base(),
            Self::Assembler(id) | Self::Beacon(id) => cache[id].base(),
            Self::Module(id) => cache[id].base(),
            Self::Quality(id) => cache[id].base(),
        }
    }

    pub fn is_available(self, cache: &DataCache) -> bool {
        match self {
            Self::Recipe(id) => cache[id].available,
            Self::Assembler(id) | Self::Beacon(id) => cache.is_entity_available(id),
            Self::Module(id) => cache.is_module_available(id),
            Self::Quality(id) => cache[id].available,
        }
    }

    fn set_in_cache(self, cache: &mut DataCache, enabled: bool) {
        match self {
            Self::Recipe(id) => cache[id].set_enabled(enabled),
            Self::Assembler(id) | Self::Beacon(id) => cache[id].set_enabled(enabled),
            Self::Module(id) => cache[id].set_enabled(enabled),
            Self::Quality(id) => cache[id].set_enabled(enabled),
        }
    }
}

fn recipes(cache: &DataCache) -> impl Iterator<Item = EnabledObject> + '_ {
    cache.recipes().values().map(|&id| EnabledObject::Recipe(id))
}

fn assemblers(cache: &DataCache) -> impl Iterator<Item = EnabledObject> + '_ {
    cache.assemblers().values().map(|&id| EnabledObject::Assembler(id))
}

fn beacons(cache: &DataCache) -> impl Iterator<Item = EnabledObject> + '_ {
    cache.beacons().values().map(|&id| EnabledObject::Beacon(id))
}

fn modules(cache: &DataCache) -> impl Iterator<Item = EnabledObject> + '_ {
    cache.modules().values().map(|&id| EnabledObject::Module(id))
}

fn qualities(cache: &DataCache) -> impl Iterator<Item = EnabledObject> + '_ {
    cache.qualities().values().map(|&id| EnabledObject::Quality(id))
}

fn all_objects(cache: &DataCache) -> impl Iterator<Item = EnabledObject> + '_ {
    recipes(cache)
        .chain(assemblers(cache))
        .chain(beacons(cache))
        .chain(modules(cache))
        .chain(qualities(cache))
}

/// The rocket assembler follows the rocket silo.
fn sync_rocket_assembler(cache: &mut DataCache) {
    let silo = cache.assemblers().get("rocket-silo").copied();
    let enabled = silo.is_some_and(|id| cache[id].enabled());
    let rocket = cache.rocket_assembler();
    cache[rocket].set_enabled(enabled);
    for (silo_name, assembler) in cache.silo_rocket_assemblers() {
        let enabled = cache
            .assemblers()
            .get(&silo_name)
            .is_some_and(|&silo| cache[silo].enabled());
        cache[assembler].set_enabled(enabled);
    }
}

/// The enabled state of a freshly loaded preset: everything available, except recipes hidden in
/// game. Qualities keep what the loader gave them.
pub fn apply_default_enabled(cache: &mut DataCache) {
    let objects: Vec<_> = recipes(cache)
        .chain(assemblers(cache))
        .chain(modules(cache))
        .chain(beacons(cache))
        .collect();
    for object in objects {
        let hidden = matches!(object, EnabledObject::Recipe(id) if cache[id].hidden_in_game);
        let enabled = object.is_available(cache) && !hidden;
        object.set_in_cache(cache, enabled);
    }
    // Usable, but unavailable so that using it raises a warning.
    let player = cache.player_assembler();
    cache[player].set_enabled(true);
    sync_rocket_assembler(cache);
    let silo = cache.assemblers().contains_key("rocket-silo");
    let rocket = cache.rocket_assembler();
    cache[rocket].available_override = silo;
    for (_, assembler) in cache.silo_rocket_assemblers() {
        cache[assembler].available_override = true;
    }
}

/// Enabled lists of a graph save, by name.
#[derive(Debug, Clone, Copy)]
pub struct SavedEnabled<'a> {
    pub beacons: &'a [String],
    pub assemblers: &'a [String],
    pub modules: &'a [String],
    pub recipes: &'a [String],
}

/// Restores the enabled state stored in a graph save (`ProductionGraphViewer.ApplySaveUi`):
/// exactly the listed names are enabled. Qualities are not stored.
pub fn restore_saved_enabled(cache: &mut DataCache, saved: SavedEnabled<'_>) {
    fn apply(cache: &mut DataCache, objects: Vec<EnabledObject>, names: &[String]) {
        let names: HashSet<&str> = names.iter().map(String::as_str).collect();
        for object in objects {
            let enabled = names.contains(object.base(cache).name());
            object.set_in_cache(cache, enabled);
        }
    }
    let objects = beacons(cache).collect();
    apply(cache, objects, saved.beacons);
    let objects = assemblers(cache).collect();
    apply(cache, objects, saved.assemblers);
    sync_rocket_assembler(cache);
    let objects = modules(cache).collect();
    apply(cache, objects, saved.modules);
    let objects = recipes(cache).collect();
    apply(cache, objects, saved.recipes);
}

/// The set of enabled objects being edited (`SettingsFormOptions.EnabledObjects`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EnabledSet {
    objects: HashSet<EnabledObject>,
}

impl EnabledSet {
    /// What is enabled in the cache now.
    pub fn from_cache(cache: &DataCache) -> Self {
        all_objects(cache).filter(|o| o.base(cache).enabled).collect()
    }

    /// The "enable all" button: everything with an available item, and the player assembler.
    pub fn all_available(cache: &DataCache) -> Self {
        let has_available_item = |id: EntityId| cache[id].associated_items.iter().any(|&i| cache[i].available);
        let mut set: Self = all_objects(cache)
            .filter(|&object| match object {
                EnabledObject::Assembler(id) | EnabledObject::Beacon(id) => has_available_item(id),
                _ => object.is_available(cache),
            })
            .collect();
        set.insert(EnabledObject::Assembler(cache.player_assembler()));
        set
    }

    pub fn contains(&self, object: EnabledObject) -> bool {
        self.objects.contains(&object)
    }

    pub fn insert(&mut self, object: EnabledObject) {
        self.objects.insert(object);
    }

    pub fn remove(&mut self, object: EnabledObject) {
        self.objects.remove(&object);
    }

    pub fn set(&mut self, object: EnabledObject, enabled: bool) {
        if enabled {
            self.insert(object);
        } else {
            self.remove(object);
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = EnabledObject> + '_ {
        self.objects.iter().copied()
    }

    pub fn len(&self) -> usize {
        self.objects.len()
    }

    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    /// Writes the set back to the cache (confirming the settings dialog). The default quality
    /// stays enabled and the rocket assembler follows the rocket silo.
    pub fn apply(&self, cache: &mut DataCache) {
        let objects: Vec<_> = all_objects(cache).collect();
        for object in objects {
            object.set_in_cache(cache, self.contains(object));
        }
        let default = cache.default_quality();
        cache[default].set_enabled(true);
        sync_rocket_assembler(cache);
    }
}

impl FromIterator<EnabledObject> for EnabledSet {
    fn from_iter<I: IntoIterator<Item = EnabledObject>>(objects: I) -> Self {
        Self {
            objects: objects.into_iter().collect(),
        }
    }
}
