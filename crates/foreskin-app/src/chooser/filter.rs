//! What the choosers list (`ItemChooserPanel` and `RecipeChooserPanel`: `GetSortedGroups`,
//! `GetSubgroupList`, the checks in the constructor), as functions of the data and the controls.

use eframe::egui::Color32;
use foreskin_data::model::{
    DataCache, DataObject, EntityData, EntityId, FRange, GroupId, ItemId, ObjectBase, RecipeId,
};
use foreskin_graph::session::Connect;

use super::layout::COLUMNS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Object {
    Item(ItemId),
    Recipe(RecipeId),
}

/// The background of an icon button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shade {
    Default,
    /// Disabled by the user ("hidden").
    Disabled,
    NoAssembler,
    Unavailable,
}

impl Shade {
    pub fn color(self) -> Color32 {
        match self {
            Self::Default => Color32::from_rgb(70, 70, 70),
            Self::Disabled => Color32::from_rgb(120, 0, 0),
            Self::NoAssembler => Color32::from_rgb(100, 100, 0),
            Self::Unavailable => Color32::from_rgb(170, 10, 160),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub object: Object,
    pub shade: Shade,
}

/// What one group shows.
#[derive(Debug, Clone)]
pub struct GroupList {
    pub group: GroupId,
    /// Rows of at most ten; every subgroup starts a new one.
    pub rows: Vec<Vec<Entry>>,
}

impl GroupList {
    fn new(group: GroupId, subgroups: impl Iterator<Item = Vec<Entry>>) -> Self {
        let rows = subgroups
            .flat_map(|list| list.chunks(COLUMNS as usize).map(<[Entry]>::to_vec).collect::<Vec<_>>())
            .collect();
        Self { group, rows }
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.rows.iter().flatten()
    }
}

/// The filter box and check boxes shared by both choosers.
#[derive(Debug, Clone, Default)]
pub struct Filters {
    pub text: String,
    pub ignore_assembler: bool,
    /// "Show Hidden" / "Show Disabled".
    pub show_hidden: bool,
    /// The app setting.
    pub show_unavailable: bool,
}

/// The item a recipe chooser is opened for, and the role check boxes.
#[derive(Debug, Clone, Copy)]
pub struct KeyItem {
    pub item: ItemId,
    /// Fuels only count at the default quality.
    pub default_quality: bool,
    pub temperature: FRange,
    pub as_ingredient: bool,
    pub as_product: bool,
    pub as_fuel: bool,
}

#[derive(Debug, Clone, Default)]
pub struct RecipeFilters {
    pub common: Filters,
    /// "Recipe Only": do not search ingredients and products.
    pub name_only: bool,
    pub key: Option<KeyItem>,
}

fn matches(base: &ObjectBase, filter: &str) -> bool {
    base.lower_friendly_name().contains(filter) || base.name().to_lowercase().contains(filter)
}

fn sorted(data: &DataCache, mut groups: Vec<GroupId>) -> Vec<GroupId> {
    groups.sort_by(|&a, &b| data[a].base.compare_order(&data[b].base));
    groups
}

fn all_groups(data: &DataCache, show_unavailable: bool) -> Vec<GroupId> {
    if show_unavailable {
        data.groups().values().copied().collect()
    } else {
        data.available_groups().collect()
    }
}

/// The group buttons of an item chooser; `requested` limits it to those items.
pub fn item_groups(data: &DataCache, show_unavailable: bool, requested: Option<&[ItemId]>) -> Vec<GroupId> {
    let shown = |item: ItemId| show_unavailable || data[item].available;
    let groups = match requested {
        Some(items) => {
            let mut groups = Vec::new();
            for &item in items.iter().filter(|&&item| shown(item)) {
                let group = data[data[item].subgroup].group;
                if let Some(group) = group.filter(|group| !groups.contains(group)) {
                    groups.push(group);
                }
            }
            groups
        }
        None => {
            let mut groups = all_groups(data, show_unavailable);
            groups.retain(|&group| {
                let mut subgroups = data[group].subgroups.iter();
                subgroups.any(|&sub| data[sub].items.iter().any(|&item| shown(item)))
            });
            groups
        }
    };
    sorted(data, groups)
}

pub fn recipe_groups(data: &DataCache, show_unavailable: bool) -> Vec<GroupId> {
    let mut groups = all_groups(data, show_unavailable);
    groups.retain(|&group| {
        data[group].subgroups.iter().any(|&sub| {
            let mut recipes = data[sub].recipes.iter();
            recipes.any(|&recipe| show_unavailable || data[recipe].available)
        })
    });
    sorted(data, groups)
}

fn item_entry(data: &DataCache, id: ItemId, filters: &Filters) -> Option<Entry> {
    let item = &data[id];
    let unavailable = filters.show_unavailable;
    if !(unavailable || item.available) || !matches(item.base(), &filters.text.to_lowercase()) {
        return None;
    }
    let usable = |recipe: RecipeId| data[recipe].enabled() && (unavailable || data[recipe].available);
    let has_assembler = |recipe: RecipeId| {
        data[recipe]
            .assemblers
            .iter()
            .any(|a| data[a].enabled() && (unavailable || data.is_entity_available(a)))
    };
    let recipes = || item.consumption_recipes.iter().chain(item.production_recipes.iter());
    let visible = recipes().any(usable);
    let valid_assembler = recipes().any(|r| usable(r) && has_assembler(r));
    let shade = match (visible && item.available, valid_assembler) {
        (true, true) => Shade::Default,
        (true, false) => Shade::NoAssembler,
        (false, _) => Shade::Disabled,
    };
    ((visible || filters.show_hidden) && (valid_assembler || filters.ignore_assembler)).then_some(Entry {
        object: Object::Item(id),
        shade,
    })
}

/// The items of every group in `groups`.
pub fn items(data: &DataCache, groups: &[GroupId], filters: &Filters, requested: Option<&[ItemId]>) -> Vec<GroupList> {
    let wanted = |item: &ItemId| requested.is_none_or(|list| list.contains(item));
    groups
        .iter()
        .map(|&group| {
            let subgroups = data[group].subgroups.iter().map(|&sub| {
                let items = data[sub].items.iter().copied().filter(&wanted);
                items.filter_map(|item| item_entry(data, item, filters)).collect()
            });
            GroupList::new(group, subgroups)
        })
        .collect()
}

fn burns(data: &DataCache, assembler: EntityId, fuel: ItemId, ignore_assembler: bool) -> bool {
    data[assembler].fuels.contains(fuel) && (data[assembler].enabled() || ignore_assembler)
}

/// `RecipeMatchesKeyItem`.
fn matches_key(data: &DataCache, id: RecipeId, key: &KeyItem, ignore_assembler: bool) -> bool {
    let recipe = &data[id];
    let item = &data[key.item];
    let range = key.temperature;
    let include_fuel = key.as_fuel && key.default_quality;
    let burning = |fuel: ItemId| recipe.assemblers.iter().any(|a| burns(data, a, fuel, ignore_assembler));

    let ingredient = recipe.ingredient(key.item);
    let consumes = ingredient.is_some_and(|i| range.ignore || i.temperature.contains_range(range));
    let product = recipe.product(key.item);
    let produces = product.is_some_and(|p| range.ignore || range.contains(p.temperature));

    (key.as_ingredient && consumes)
        || (key.as_product && produces)
        || (key.as_ingredient && include_fuel && !item.fuels_entities.is_empty() && burning(key.item))
        || (key.as_product && include_fuel && item.fuel_origin.is_some_and(burning))
}

fn recipe_entry(data: &DataCache, id: RecipeId, filters: &RecipeFilters, text: &str) -> Option<Entry> {
    let common = &filters.common;
    if let Some(key) = &filters.key
        && !matches_key(data, id, key, common.ignore_assembler)
    {
        return None;
    }
    let recipe = &data[id];
    let enabled_assembler = recipe.assemblers.iter().any(|a| data[a].enabled());
    if !((recipe.enabled() || common.show_hidden)
        && (enabled_assembler || common.ignore_assembler)
        && (recipe.available || common.show_unavailable))
    {
        return None;
    }
    let named = |item: ItemId| matches(data[item].base(), text);
    let found = matches(recipe.base(), text)
        || (!filters.name_only
            && (recipe.ingredients.iter().any(|i| named(i.item)) || recipe.products.iter().any(|p| named(p.item))));
    if !found {
        return None;
    }
    let shade = if !recipe.enabled() {
        Shade::Disabled
    } else if !recipe.available || !recipe.assemblers.iter().any(|a| data.is_entity_available(a)) {
        Shade::Unavailable
    } else if !enabled_assembler {
        Shade::NoAssembler
    } else {
        Shade::Default
    };
    Some(Entry {
        object: Object::Recipe(id),
        shade,
    })
}

/// The recipes of every group in `groups`.
pub fn recipes(data: &DataCache, groups: &[GroupId], filters: &RecipeFilters) -> Vec<GroupList> {
    let text = filters.common.text.to_lowercase();
    groups
        .iter()
        .map(|&group| {
            let subgroups = data[group].subgroups.iter().map(|&sub| {
                let recipes = data[sub].recipes.iter();
                recipes
                    .filter_map(|&recipe| recipe_entry(data, recipe, filters, &text))
                    .collect()
            });
            GroupList::new(group, subgroups)
        })
        .collect()
}

/// The group to show: `selected`, or if it is empty the leftmost non-empty group before it,
/// else the rightmost after it (as C#, which keeps overwriting its pick), else `selected`.
pub fn working_group(lists: &[GroupList], selected: usize) -> usize {
    if lists.get(selected).is_none_or(|list| !list.is_empty()) {
        return selected;
    }
    let filled = |&i: &usize| !lists[i].is_empty();
    (0..=selected)
        .find(filled)
        .or_else(|| (selected..lists.len()).rev().find(filled))
        .unwrap_or(selected)
}

/// Which parts a recipe chooser has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RecipeControls {
    /// The initial check marks.
    pub as_ingredient: bool,
    pub as_product: bool,
    /// The filter and the icons; absent if the item has no recipe to offer.
    pub grid: bool,
    pub role_row: bool,
    pub fuel_box: bool,
    /// "Source", "Pass-Through", "Output".
    pub source: bool,
    pub passthrough: bool,
    pub output: bool,
    pub spoil: bool,
    pub unspoil: bool,
    pub plant: bool,
    pub unplant: bool,
}

/// `key` is the item and whether its quality is the default one.
pub fn recipe_controls(
    data: &DataCache,
    key: Option<(ItemId, bool)>,
    connect: Connect,
    show_unavailable: bool,
) -> RecipeControls {
    let as_ingredient = matches!(connect, Connect::Consumer(_) | Connect::Disconnected);
    let as_product = matches!(connect, Connect::Supplier(_) | Connect::Disconnected);
    let mut controls = RecipeControls {
        as_ingredient,
        as_product,
        grid: true,
        role_row: true,
        fuel_box: true,
        ..RecipeControls::default()
    };
    let Some((id, default_quality)) = key else {
        return controls;
    };
    let item = &data[id];
    controls.source = as_product;
    controls.passthrough = true;
    controls.output = as_ingredient;
    controls.spoil = as_ingredient && item.spoil_result.is_some();
    controls.unspoil = as_product && !item.spoil_origins.is_empty();
    controls.plant = as_ingredient && item.plant_result.is_some();
    controls.unplant = as_product && default_quality && !item.plant_origins.is_empty();

    let listed = |recipe: RecipeId| show_unavailable || data[recipe].available;
    let fuels = |item: ItemId| {
        default_quality
            && data[item].fuels_entities.iter().any(|entity| match &data[entity].data {
                EntityData::Assembler(assembler) => {
                    data[entity].enabled() && assembler.recipes.iter().any(|r| data[r].enabled())
                }
                EntityData::Beacon(_) => false,
            })
    };
    let consumption = item.consumption_recipes.iter().any(listed);
    let fuel_consumption = fuels(id);
    let production = item.production_recipes.iter().any(listed);
    let fuel_production = item.fuel_origin.is_some_and(fuels);

    if !(as_ingredient && (consumption || fuel_consumption)) && !(as_product && (production || fuel_production)) {
        controls.grid = false;
        controls.role_row = false;
        controls.fuel_box = false;
    } else if as_ingredient && as_product {
        controls.fuel_box = fuel_consumption || fuel_production;
    } else if as_ingredient {
        controls.fuel_box = !item.fuels_entities.is_empty();
    }
    controls
}

#[cfg(test)]
mod tests;
