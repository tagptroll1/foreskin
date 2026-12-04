//! Logic parts of `SettingsFormEnabledObjectsTests.cs`, and the enabled-set rules. The virtual
//! list size test is WinForms only.

use std::collections::HashSet;

use super::*;
use crate::model::{
    EnergySource, Entity, EntityKind, Icon, Item, ItemId, Module, NameMap, Quality, Recipe, Subgroup, Technology,
    TechnologyId,
};

#[test]
fn icon_index_reuses_the_same_icon() {
    let mut index = EnabledObjectsIconIndex::default();
    let shared = Icon::Cached("shared".to_string());
    let first = index.image_index(&shared);
    assert_eq!(index.image_index(&shared), first);
    assert_eq!(index.icons().len(), 2);
    assert_eq!(index.image_index(&Icon::Unknown), 0);
}

#[test]
fn recipes_sharing_an_icon_share_one_image() {
    let mut cache = DataCache::new(false);
    let subgroup = cache.insert_subgroup(Subgroup::new("test", "a"));
    let ours: Vec<RecipeId> = ["a", "b", "c"]
        .iter()
        .map(|suffix| {
            let mut recipe = Recipe::new(format!("§§test:recipe-{suffix}"), *suffix, subgroup, "z");
            recipe.base.icon = Icon::Cached("shared".to_string());
            cache.insert_recipe(recipe)
        })
        .collect();

    let mut index = EnabledObjectsIconIndex::default();
    let listed = listed_objects(&cache, ObjectList::Recipes, true, "");
    let images: Vec<(EnabledObject, usize)> = listed
        .iter()
        .map(|&o| (o, index.image_index(&o.base(&cache).icon)))
        .collect();
    let used: HashSet<usize> = images
        .iter()
        .filter(|(o, _)| matches!(o, EnabledObject::Recipe(id) if ours.contains(id)))
        .map(|&(_, image)| image)
        .collect();
    assert_eq!(used.len(), 1);
    assert!(index.icons().len() < ours.len() + 3);
}

/// Two packs, the second needing the first; each tier unlocks the buildings of one item.
struct Research {
    cache: DataCache,
    red: ItemId,
    green: ItemId,
    first: TechnologyId,
    second: TechnologyId,
    early: [EnabledObject; 3],
    late: [EnabledObject; 3],
    quality: EnabledObject,
}

fn research() -> Research {
    let mut cache = DataCache::new(false);
    let subgroup = cache.insert_subgroup(Subgroup::new("test", "a"));
    let item = |cache: &mut DataCache, name: &str| cache.insert_item(Item::new(name, name, subgroup, "a"));
    let red = item(&mut cache, "red");
    let green = item(&mut cache, "green");
    cache.science_packs_mut().extend([red, green]);
    cache
        .science_pack_prerequisites_mut()
        .insert(green, [red].into_iter().collect());

    // A recipe making an item named like the module, the machine and the beacon of one tier.
    let tier = |cache: &mut DataCache, name: &str, packs: &[ItemId]| {
        let made = item(cache, name);
        let recipe = cache.insert_recipe(Recipe::new(name, name, subgroup, "a"));
        cache.recipe_add_product(recipe, made, 1.0, 0.0, f64::NAN);
        cache[made].production_recipes.insert(recipe);
        let mut technology = Technology::new(name, name);
        for &pack in packs {
            technology.add_science_pack(pack, 1.0);
        }
        technology.unlocked_recipes.insert(recipe);
        let technology = cache.insert_technology(technology);
        cache[recipe].unlock_technologies.insert(technology);
        let machine = format!("{name}-machine");
        let mut assembler = Entity::new(machine.clone(), machine, EntityKind::Assembler, EnergySource::Electric);
        assembler.associated_items.push(made);
        let assembler = cache.insert_entity(assembler);
        let beacon = format!("{name}-beacon");
        let mut beacon = Entity::new_beacon(beacon.clone(), beacon, EnergySource::Electric);
        beacon.associated_items.push(made);
        cache.insert_entity(beacon);
        let module = cache.insert_module(Module::new(name, name));
        let objects = [
            EnabledObject::Recipe(recipe),
            EnabledObject::Assembler(assembler),
            EnabledObject::Module(module),
        ];
        (technology, objects)
    };
    let (first, early) = tier(&mut cache, "early", &[red]);
    let (second, late) = tier(&mut cache, "late", &[red, green]);
    let quality = EnabledObject::Quality(cache.insert_quality(Quality::new("rare", "Rare", "b")));
    Research {
        cache,
        red,
        green,
        first,
        second,
        early,
        late,
        quality,
    }
}

fn contains_all(set: &EnabledSet, objects: &[EnabledObject]) -> bool {
    objects.iter().all(|&o| set.contains(o))
}

fn contains_none(set: &EnabledSet, objects: &[EnabledObject]) -> bool {
    objects.iter().all(|&o| !set.contains(o))
}

#[test]
fn science_packs_research_only_covered_technologies() {
    let r = research();
    let set = EnabledSet::from_science_packs(&r.cache, &HashSet::from([r.red]));
    assert!(contains_all(&set, &r.early));
    assert!(contains_none(&set, &r.late));
    assert!(set.contains(EnabledObject::Assembler(r.cache.player_assembler())));
    assert!(!set.contains(r.quality));
    let beacon = r.cache.beacons().get("early-beacon").copied().unwrap();
    assert!(set.contains(EnabledObject::Beacon(beacon)));

    let set = EnabledSet::from_science_packs(&r.cache, &HashSet::from([r.red, r.green]));
    assert!(contains_all(&set, &r.early) && contains_all(&set, &r.late));
}

#[test]
fn unavailable_technologies_are_not_researched_by_packs() {
    let mut r = research();
    r.cache[r.first].available = false;
    let set = EnabledSet::from_science_packs(&r.cache, &HashSet::from([r.red]));
    assert!(contains_none(&set, &r.early));
}

#[test]
fn researched_technology_list_enables_what_it_unlocks() {
    let r = research();
    let set = EnabledSet::from_researched_technologies(&r.cache, [r.second]);
    assert!(contains_all(&set, &r.late));
    assert!(contains_none(&set, &r.early));
}

#[test]
fn save_file_recipes_and_foreman_recipes_are_enabled() {
    let r = research();
    let mut saved = NameMap::default();
    saved.insert("early", true);
    saved.insert("late", false);
    let set = EnabledSet::from_save_recipes(&r.cache, &saved);
    assert!(contains_all(&set, &r.early));
    assert!(contains_none(&set, &r.late));
    assert!(set.contains(EnabledObject::Recipe(r.cache.helpers().heat_recipe)));
}

#[test]
fn science_pack_selection_follows_prerequisites() {
    let r = research();
    let mut selection = SciencePackSelection::default();
    selection.toggle(&r.cache, r.green);
    assert!(selection.is_selected(r.red) && selection.is_selected(r.green));
    selection.toggle(&r.cache, r.green);
    assert!(selection.is_selected(r.red) && !selection.is_selected(r.green));
    selection.toggle(&r.cache, r.green);
    selection.toggle(&r.cache, r.red);
    assert!(selection.selected().is_empty());
}

#[test]
fn editing_and_applying_a_set() {
    let mut r = research();
    let mut set = EnabledSet::from_cache(&r.cache);
    assert!(contains_all(&set, &r.early) && set.contains(r.quality));
    set.set(r.early[0], false);
    set.set(r.quality, false);
    set.apply(&mut r.cache);
    assert!(!r.early[0].base(&r.cache).enabled);
    assert!(!r.quality.base(&r.cache).enabled);
    assert!(r.early[1].base(&r.cache).enabled);
    // The default (here the error quality, which is not listed) is forced on.
    assert!(r.cache[r.cache.default_quality()].enabled());
    // Without a rocket silo the rocket assembler is off.
    assert!(!r.cache[r.cache.rocket_assembler()].enabled());
    set.set(r.early[0], true);
    assert!(set.contains(r.early[0]));
}

#[test]
fn defaults_follow_availability_and_hidden_recipes() {
    let mut r = research();
    let EnabledObject::Recipe(early) = r.early[0] else {
        unreachable!()
    };
    let EnabledObject::Recipe(late) = r.late[0] else {
        unreachable!()
    };
    r.cache[early].hidden_in_game = true;
    r.cache[late].available = false;
    apply_default_enabled(&mut r.cache);
    assert!(!r.cache[early].enabled() && !r.cache[late].enabled());
    // The early machine's item still has an available recipe, the late one's does not.
    assert!(r.early[1].base(&r.cache).enabled);
    assert!(!r.late[1].base(&r.cache).enabled);
    assert!(r.cache[r.cache.player_assembler()].enabled());
}

#[test]
fn enable_all_takes_what_has_available_items() {
    let mut r = research();
    let EnabledObject::Recipe(late) = r.late[0] else {
        unreachable!()
    };
    let made = r.cache.items().get("late").copied().unwrap();
    r.cache[late].available = false;
    r.cache[made].available = false;
    let set = EnabledSet::all_available(&r.cache);
    assert!(contains_all(&set, &r.early) && set.contains(r.quality));
    assert!(contains_none(&set, &r.late));
    assert!(set.contains(EnabledObject::Assembler(r.cache.player_assembler())));
}

#[test]
fn lists_hide_unavailable_objects_unless_asked() {
    let mut r = research();
    let EnabledObject::Recipe(early) = r.early[0] else {
        unreachable!()
    };
    r.cache[early].available = false;
    let shown = listed_objects(&r.cache, ObjectList::Recipes, false, "LA");
    assert_eq!(shown, [r.late[0]]);
    let shown = listed_objects(&r.cache, ObjectList::Recipes, true, "l");
    // Available first.
    assert_eq!(shown.last(), Some(&r.early[0]));
    assert!(listed_objects(&r.cache, ObjectList::Miners, true, "").is_empty());
}

#[test]
fn saved_lists_enable_exactly_the_names() {
    let mut r = research();
    let recipes = ["late".to_string()];
    let machines = ["early-machine".to_string()];
    restore_saved_enabled(
        &mut r.cache,
        SavedEnabled {
            beacons: &[],
            assemblers: &machines,
            modules: &[],
            recipes: &recipes,
        },
    );
    assert!(!r.early[0].base(&r.cache).enabled && r.late[0].base(&r.cache).enabled);
    assert!(r.early[1].base(&r.cache).enabled && !r.late[1].base(&r.cache).enabled);
    assert!(!r.early[2].base(&r.cache).enabled);
    assert!(r.quality.base(&r.cache).enabled);
}
