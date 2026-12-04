//! Enabling from research: science pack selection, researched technologies and save files.
//!
//! All of these replace the whole set. None of them adds qualities (as in C#).

use std::collections::HashSet;

use super::{EnabledObject, EnabledSet, assemblers, beacons, modules};
use crate::model::{DataCache, ItemId, NameMap, RecipeId, TechnologyId};

impl EnabledSet {
    /// Researches every available technology whose science packs are all in `packs`
    /// (`SciencePacksLoadForm`).
    pub fn from_science_packs(cache: &DataCache, packs: &HashSet<ItemId>) -> Self {
        let covered = |&id: &TechnologyId| {
            let technology = &cache[id];
            technology.available && technology.science_packs.iter().all(|(p, _)| packs.contains(p))
        };
        let researched = cache.technologies().values().copied().filter(covered);
        Self::from_unlocked(cache, researched)
    }

    /// Enables what the listed technologies, and the starting technology, unlock.
    pub fn from_researched_technologies(
        cache: &DataCache,
        technologies: impl IntoIterator<Item = TechnologyId>,
    ) -> Self {
        let researched = std::iter::once(cache.starting_tech()).chain(technologies);
        Self::from_unlocked(cache, researched)
    }

    /// Enables the recipes a save file reports as enabled, and Foreman's own `§§` recipes
    /// (`SaveFileLoadForm.ProcessSaveData`). The save's technologies are deliberately not used:
    /// a recipe may be enabled outside of research.
    pub fn from_save_recipes(cache: &DataCache, saved: &NameMap<bool>) -> Self {
        let keep = |name: &str| name.starts_with("§§") || saved.get(name) == Some(&true);
        let enabled = cache.recipes().iter().filter(|(name, _)| keep(name));
        Self::from_recipes(cache, enabled.map(|(_, &id)| id))
    }

    fn from_unlocked(cache: &DataCache, technologies: impl Iterator<Item = TechnologyId>) -> Self {
        let unlocked = technologies.flat_map(|t| cache[t].unlocked_recipes.iter());
        Self::from_recipes(cache, unlocked)
    }

    /// The recipes, the player assembler, and every assembler, beacon and module whose item one
    /// of those recipes produces.
    fn from_recipes(cache: &DataCache, enabled: impl Iterator<Item = RecipeId>) -> Self {
        let mut set: Self = enabled.map(EnabledObject::Recipe).collect();
        set.insert(EnabledObject::Assembler(cache.player_assembler()));

        let produced = |set: &Self, item: ItemId| {
            let mut producers = cache[item].production_recipes.iter();
            producers.any(|r| set.contains(EnabledObject::Recipe(r)))
        };
        let built: Vec<EnabledObject> = assemblers(cache)
            .chain(beacons(cache))
            .chain(modules(cache))
            .filter(|&object| match object {
                EnabledObject::Assembler(id) | EnabledObject::Beacon(id) => {
                    cache[id].associated_items.iter().any(|&i| produced(&set, i))
                }
                EnabledObject::Module(id) => cache.module_associated_item(id).is_some_and(|i| produced(&set, i)),
                EnabledObject::Recipe(_) | EnabledObject::Quality(_) => false,
            })
            .collect();
        for object in built {
            set.insert(object);
        }
        set
    }
}

/// The toggle buttons of the science pack dialog.
#[derive(Debug, Clone, Default)]
pub struct SciencePackSelection {
    selected: HashSet<ItemId>,
}

impl SciencePackSelection {
    pub fn is_selected(&self, pack: ItemId) -> bool {
        self.selected.contains(&pack)
    }

    pub fn selected(&self) -> &HashSet<ItemId> {
        &self.selected
    }

    /// Selecting a pack also selects its prerequisites; deselecting it also deselects every
    /// pack that needs it.
    pub fn toggle(&mut self, cache: &DataCache, pack: ItemId) {
        let select = !self.is_selected(pack);
        let prerequisites = cache.science_pack_prerequisites();
        let needs = |a: ItemId, b: ItemId| prerequisites.get(&a).is_some_and(|set| set.contains(b));
        if select {
            self.selected.insert(pack);
            let required = cache.science_packs().iter().filter(|&&other| needs(pack, other));
            self.selected.extend(required.copied());
        } else {
            self.selected.remove(&pack);
            self.selected.retain(|&other| !needs(other, pack));
        }
    }

    pub fn enabled_set(&self, cache: &DataCache) -> EnabledSet {
        EnabledSet::from_science_packs(cache, &self.selected)
    }
}
