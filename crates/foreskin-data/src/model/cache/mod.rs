//! Loaded preset data (`DataCache.cs`, `DataCacheStore.cs`).

mod bootstrap;
mod derived;
mod import;
mod links;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::ops::{Index, IndexMut};

use super::{
    DataObject, Entity, EntityId, Group, GroupId, IdSet, Item, ItemId, Module, ModuleId, NameMap, PlantProcess,
    PlantProcessId, PlantShort, Quality, QualityId, Recipe, RecipeId, RecipeShort, Subgroup, SubgroupId, Technology,
    TechnologyId,
};
use crate::icons::IconEntry;

pub use bootstrap::HelperIds;

/// Name prefix of the rocket assemblers made for silos other than `rocket-silo`; the silo's
/// name follows.
pub const ROCKET_ASSEMBLER_PREFIX: &str = "§§a:rocket-assembler:";
pub use import::ImportError;

#[derive(Debug, Default)]
struct Arenas {
    groups: Vec<Group>,
    subgroups: Vec<Subgroup>,
    items: Vec<Item>,
    recipes: Vec<Recipe>,
    qualities: Vec<Quality>,
    technologies: Vec<Technology>,
    entities: Vec<Entity>,
    modules: Vec<Module>,
    plant_processes: Vec<PlantProcess>,
}

#[derive(Debug, Default)]
struct Store {
    included_mods: NameMap<String>,

    groups: NameMap<GroupId>,
    subgroups: NameMap<SubgroupId>,
    items: NameMap<ItemId>,
    recipes: NameMap<RecipeId>,
    qualities: NameMap<QualityId>,
    technologies: NameMap<TechnologyId>,
    assemblers: NameMap<EntityId>,
    beacons: NameMap<EntityId>,
    modules: NameMap<ModuleId>,
    plant_processes: NameMap<PlantProcessId>,

    science_packs: Vec<ItemId>,
    science_pack_prerequisites: HashMap<ItemId, IdSet<ItemId>>,

    missing_qualities: NameMap<QualityId>,
    missing_items: NameMap<ItemId>,
    missing_assemblers: NameMap<EntityId>,
    missing_modules: NameMap<ModuleId>,
    missing_beacons: NameMap<EntityId>,
    missing_recipes: Vec<(RecipeShort, RecipeId)>,
    missing_plant_processes: Vec<(PlantShort, PlantProcessId)>,
}

/// Loaded Factorio preset data: items, recipes, technologies, entities.
///
/// `cache[id]` reads or writes an object. `add_*` only creates it; `insert_*` also registers
/// it by name. The C# loader's internal collections are the `*_mut` accessors.
#[derive(Debug)]
pub struct DataCache {
    arenas: Arenas,
    store: Store,
    helpers: HelperIds,
    use_recipe_filter_lists: bool,
    default_quality: QualityId,
    quality_max_chain_length: u32,
    pub preset_name: Option<String>,
    pub version: i32,
    /// The preset's icon cache by icon name; empty when icons were not loaded.
    pub icons: HashMap<String, IconEntry>,
    /// Why the icon cache could not be read; the preset then loads without icons.
    pub icon_cache_error: Option<String>,
}

impl DataCache {
    pub fn new(use_recipe_filter_lists: bool) -> Self {
        let mut arenas = Arenas::default();
        let helpers = bootstrap::generate_helper_objects(&mut arenas);
        let mut cache = Self {
            arenas,
            store: Store::default(),
            helpers,
            use_recipe_filter_lists,
            default_quality: helpers.error_quality,
            quality_max_chain_length: 0,
            preset_name: None,
            version: 0,
            icons: HashMap::new(),
            icon_cache_error: None,
        };
        cache.register_helper_objects();
        cache
    }

    /// Drops all loaded data. Foreman's helper objects stay (same ids and recipe ids), with
    /// their links to dropped objects reset. All other ids become invalid.
    pub fn clear(&mut self) {
        let mut fresh = Self::new(self.use_recipe_filter_lists);
        for id in [self.helpers.heat_recipe, self.helpers.burner_recipe] {
            fresh[id].recipe_id = self[id].recipe_id;
        }
        fresh.preset_name = self.preset_name.take();
        fresh.version = self.version;
        fresh.quality_max_chain_length = self.quality_max_chain_length;
        *self = fresh;
    }

    pub fn use_recipe_filter_lists(&self) -> bool {
        self.use_recipe_filter_lists
    }

    /// Ids of Foreman's own objects.
    pub fn helpers(&self) -> &HelperIds {
        &self.helpers
    }

    pub fn player_assembler(&self) -> EntityId {
        self.helpers.player_assembler
    }

    pub fn rocket_assembler(&self) -> EntityId {
        self.helpers.rocket_assembler
    }

    /// Whether the entity is a synthetic rocket assembler: the shared one or one of a silo.
    pub fn is_rocket_assembler(&self, id: EntityId) -> bool {
        id == self.helpers.rocket_assembler || self[id].name().starts_with(ROCKET_ASSEMBLER_PREFIX)
    }

    /// The per-silo rocket assemblers with the name of the silo each one follows.
    pub fn silo_rocket_assemblers(&self) -> Vec<(String, EntityId)> {
        let silo_of = |name: &str| name.strip_prefix(ROCKET_ASSEMBLER_PREFIX).map(str::to_string);
        self.store
            .assemblers
            .iter()
            .filter_map(|(name, &id)| Some((silo_of(name)?, id)))
            .collect()
    }

    pub fn starting_tech(&self) -> TechnologyId {
        self.helpers.starting_tech
    }

    pub fn missing_subgroup(&self) -> SubgroupId {
        self.helpers.missing_subgroup
    }

    /// The error quality until a preset sets one.
    pub fn default_quality(&self) -> QualityId {
        self.default_quality
    }

    pub fn set_default_quality(&mut self, quality: QualityId) {
        self.default_quality = quality;
    }

    pub fn quality_max_chain_length(&self) -> u32 {
        self.quality_max_chain_length
    }

    pub fn science_packs(&self) -> &[ItemId] {
        &self.store.science_packs
    }

    pub fn science_packs_mut(&mut self) -> &mut Vec<ItemId> {
        &mut self.store.science_packs
    }

    /// Science pack -> packs needed to get it.
    pub fn science_pack_prerequisites(&self) -> &HashMap<ItemId, IdSet<ItemId>> {
        &self.store.science_pack_prerequisites
    }

    pub fn science_pack_prerequisites_mut(&mut self) -> &mut HashMap<ItemId, IdSet<ItemId>> {
        &mut self.store.science_pack_prerequisites
    }

    pub fn missing_recipes(&self) -> &[(RecipeShort, RecipeId)] {
        &self.store.missing_recipes
    }

    /// Looks a missing recipe up by name, ingredient names and product names.
    pub fn missing_recipe(&self, short: &RecipeShort) -> Option<RecipeId> {
        self.store
            .missing_recipes
            .iter()
            .find(|(key, _)| key.matches_names(short))
            .map(|(_, id)| *id)
    }

    pub fn missing_plant_processes(&self) -> &[(PlantShort, PlantProcessId)] {
        &self.store.missing_plant_processes
    }

    pub fn missing_plant_process(&self, short: &PlantShort) -> Option<PlantProcessId> {
        self.store
            .missing_plant_processes
            .iter()
            .find(|(key, _)| key == short)
            .map(|(_, id)| *id)
    }

    pub fn available_groups(&self) -> impl Iterator<Item = GroupId> + '_ {
        let all = self.store.groups.values().copied();
        all.filter(move |&id| self[id].available)
    }

    pub fn available_subgroups(&self) -> impl Iterator<Item = SubgroupId> + '_ {
        let all = self.store.subgroups.values().copied();
        all.filter(move |&id| self[id].available)
    }

    pub fn available_qualities(&self) -> impl Iterator<Item = QualityId> + '_ {
        let all = self.store.qualities.values().copied();
        all.filter(move |&id| self[id].available)
    }

    pub fn available_items(&self) -> impl Iterator<Item = ItemId> + '_ {
        let all = self.store.items.values().copied();
        all.filter(move |&id| self[id].available)
    }

    pub fn available_recipes(&self) -> impl Iterator<Item = RecipeId> + '_ {
        let all = self.store.recipes.values().copied();
        all.filter(move |&id| self[id].available)
    }

    pub fn available_plant_processes(&self) -> impl Iterator<Item = PlantProcessId> + '_ {
        let all = self.store.plant_processes.values().copied();
        all.filter(move |&id| self[id].available)
    }
}

macro_rules! name_maps {
    ($($name:ident, $name_mut:ident: $value:ty;)+) => {
        impl DataCache {$(
            pub fn $name(&self) -> &NameMap<$value> {
                &self.store.$name
            }

            pub fn $name_mut(&mut self) -> &mut NameMap<$value> {
                &mut self.store.$name
            }
        )+}
    };
}

name_maps! {
    included_mods, included_mods_mut: String;
    groups, groups_mut: GroupId;
    subgroups, subgroups_mut: SubgroupId;
    items, items_mut: ItemId;
    recipes, recipes_mut: RecipeId;
    qualities, qualities_mut: QualityId;
    technologies, technologies_mut: TechnologyId;
    assemblers, assemblers_mut: EntityId;
    beacons, beacons_mut: EntityId;
    modules, modules_mut: ModuleId;
    plant_processes, plant_processes_mut: PlantProcessId;
    missing_qualities, missing_qualities_mut: QualityId;
    missing_items, missing_items_mut: ItemId;
    missing_assemblers, missing_assemblers_mut: EntityId;
    missing_modules, missing_modules_mut: ModuleId;
    missing_beacons, missing_beacons_mut: EntityId;
}

fn push<T>(arena: &mut Vec<T>, value: T) -> u32 {
    let id = u32::try_from(arena.len()).expect("arena exceeds u32 ids");
    arena.push(value);
    id
}

macro_rules! arena {
    ($id:ident, $type:ty, $field:ident) => {
        impl Index<$id> for DataCache {
            type Output = $type;

            fn index(&self, id: $id) -> &$type {
                &self.arenas.$field[id.index()]
            }
        }

        impl IndexMut<$id> for DataCache {
            fn index_mut(&mut self, id: $id) -> &mut $type {
                &mut self.arenas.$field[id.index()]
            }
        }
    };
}

arena!(GroupId, Group, groups);
arena!(SubgroupId, Subgroup, subgroups);
arena!(ItemId, Item, items);
arena!(RecipeId, Recipe, recipes);
arena!(QualityId, Quality, qualities);
arena!(TechnologyId, Technology, technologies);
arena!(EntityId, Entity, entities);
arena!(ModuleId, Module, modules);
arena!(PlantProcessId, PlantProcess, plant_processes);

macro_rules! add_and_insert {
    ($add:ident, $insert:ident, $id:ident, $type:ty, $field:ident) => {
        impl DataCache {
            pub fn $add(&mut self, value: $type) -> $id {
                $id(push(&mut self.arenas.$field, value))
            }

            pub fn $insert(&mut self, value: $type) -> $id {
                let name = value.name().to_string();
                let id = self.$add(value);
                self.store.$field.insert(name, id);
                id
            }
        }
    };
}

add_and_insert!(add_group, insert_group, GroupId, Group, groups);
add_and_insert!(add_subgroup, insert_subgroup, SubgroupId, Subgroup, subgroups);
add_and_insert!(add_quality, insert_quality, QualityId, Quality, qualities);
add_and_insert!(
    add_technology,
    insert_technology,
    TechnologyId,
    Technology,
    technologies
);
add_and_insert!(add_module, insert_module, ModuleId, Module, modules);
add_and_insert!(
    add_plant_process,
    insert_plant_process,
    PlantProcessId,
    PlantProcess,
    plant_processes
);

impl DataCache {
    /// Creates the item and lists it in its subgroup.
    pub fn add_item(&mut self, item: Item) -> ItemId {
        let subgroup = item.subgroup;
        let id = ItemId(push(&mut self.arenas.items, item));
        self[subgroup].items.push(id);
        id
    }

    pub fn insert_item(&mut self, item: Item) -> ItemId {
        let name = item.name().to_string();
        let id = self.add_item(item);
        self.store.items.insert(name, id);
        id
    }

    /// Creates the recipe and lists it in its subgroup.
    pub fn add_recipe(&mut self, recipe: Recipe) -> RecipeId {
        let subgroup = recipe.subgroup;
        let id = RecipeId(push(&mut self.arenas.recipes, recipe));
        self[subgroup].recipes.push(id);
        id
    }

    pub fn insert_recipe(&mut self, recipe: Recipe) -> RecipeId {
        let name = recipe.name().to_string();
        let id = self.add_recipe(recipe);
        self.store.recipes.insert(name, id);
        id
    }

    pub fn add_entity(&mut self, entity: Entity) -> EntityId {
        EntityId(push(&mut self.arenas.entities, entity))
    }

    /// Creates the entity and registers it under assemblers or beacons by its data.
    pub fn insert_entity(&mut self, entity: Entity) -> EntityId {
        let name = entity.name().to_string();
        let is_beacon = entity.beacon().is_some();
        let id = self.add_entity(entity);
        if is_beacon {
            self.store.beacons.insert(name, id);
        } else {
            self.store.assemblers.insert(name, id);
        }
        id
    }
}
