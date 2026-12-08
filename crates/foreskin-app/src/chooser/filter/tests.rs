use foreskin_data::model::{DataCache, DataObject, FRange, ItemId, RecipeId};
use foreskin_graph::session::Connect;

use super::super::test_support::{item, recipe, vanilla};
use super::*;

fn listed_recipes(data: &DataCache, filters: &RecipeFilters) -> Vec<(RecipeId, Shade)> {
    let groups = recipe_groups(data, filters.common.show_unavailable);
    let lists = recipes(data, &groups, filters);
    lists
        .iter()
        .flat_map(GroupList::entries)
        .filter_map(|entry| match entry.object {
            Object::Recipe(id) => Some((id, entry.shade)),
            Object::Item(_) => None,
        })
        .collect()
}

fn listed_items(data: &DataCache, filters: &Filters, requested: Option<&[ItemId]>) -> Vec<ItemId> {
    let groups = item_groups(data, filters.show_unavailable, requested);
    let lists = items(data, &groups, filters, requested);
    lists
        .iter()
        .flat_map(GroupList::entries)
        .filter_map(|entry| match entry.object {
            Object::Item(id) => Some(id),
            Object::Recipe(_) => None,
        })
        .collect()
}

fn shade_of(data: &DataCache, filters: &RecipeFilters, name: &str) -> Option<Shade> {
    let wanted = recipe(data, name);
    let found = listed_recipes(data, filters).into_iter().find(|&(id, _)| id == wanted);
    found.map(|(_, shade)| shade)
}

fn search(text: &str) -> RecipeFilters {
    RecipeFilters {
        common: Filters {
            text: text.into(),
            ..Filters::default()
        },
        ..RecipeFilters::default()
    }
}

fn keyed(data: &DataCache, name: &str, as_ingredient: bool, as_product: bool, as_fuel: bool) -> RecipeFilters {
    RecipeFilters {
        common: Filters {
            ignore_assembler: true,
            ..Filters::default()
        },
        name_only: false,
        key: Some(KeyItem {
            item: item(data, name),
            default_quality: true,
            temperature: FRange::ignored(),
            as_ingredient,
            as_product,
            as_fuel,
        }),
    }
}

#[test]
fn search_matches_internal_and_localized_names_ignoring_case() {
    let data = vanilla();
    for text in ["IRON PLATE", "iron-plate"] {
        let found = listed_items(
            &data,
            &Filters {
                text: text.into(),
                ..Filters::default()
            },
            None,
        );
        assert!(found.contains(&item(&data, "iron-plate")), "{text}");
        assert!(!found.contains(&item(&data, "copper-plate")), "{text}");
    }
    assert!(shade_of(&data, &search("iron-gear"), "iron-gear-wheel").is_some());
    assert!(shade_of(&data, &search("iron-gear"), "iron-plate").is_none());
}

#[test]
fn recipe_only_skips_ingredients_and_products() {
    let data = vanilla();
    let mut filters = search("iron plate");
    assert!(shade_of(&data, &filters, "iron-gear-wheel").is_some());
    filters.name_only = true;
    assert!(shade_of(&data, &filters, "iron-gear-wheel").is_none());
    assert!(shade_of(&data, &filters, "iron-plate").is_some());
}

#[test]
fn recipes_without_an_enabled_assembler_need_ignore_assembler() {
    let mut data = vanilla();
    let gear = recipe(&data, "iron-gear-wheel");
    let assemblers: Vec<_> = data[gear].assemblers.iter().collect();
    for assembler in assemblers {
        data[assembler].set_enabled(false);
    }
    let mut filters = search("");
    assert_eq!(shade_of(&data, &filters, "iron-gear-wheel"), None);
    filters.common.ignore_assembler = true;
    assert_eq!(shade_of(&data, &filters, "iron-gear-wheel"), Some(Shade::NoAssembler));
}

#[test]
fn disabled_recipes_need_show_disabled() {
    let mut data = vanilla();
    let gear = recipe(&data, "iron-gear-wheel");
    assert_eq!(shade_of(&data, &search(""), "iron-gear-wheel"), Some(Shade::Default));
    data[gear].set_enabled(false);
    let mut filters = search("");
    assert_eq!(shade_of(&data, &filters, "iron-gear-wheel"), None);
    filters.common.show_hidden = true;
    assert_eq!(shade_of(&data, &filters, "iron-gear-wheel"), Some(Shade::Disabled));
}

#[test]
fn a_preselected_item_filters_by_ingredient_and_product() {
    let data = vanilla();
    let consumers = keyed(&data, "iron-plate", true, false, false);
    assert!(shade_of(&data, &consumers, "iron-gear-wheel").is_some());
    assert!(shade_of(&data, &consumers, "iron-plate").is_none());
    let producers = keyed(&data, "iron-plate", false, true, false);
    assert!(shade_of(&data, &producers, "iron-gear-wheel").is_none());
    assert!(shade_of(&data, &producers, "iron-plate").is_some());
}

#[test]
fn the_fuel_box_adds_recipes_of_buildings_burning_the_item() {
    let data = vanilla();
    let without = keyed(&data, "coal", true, false, false);
    assert!(shade_of(&data, &without, "iron-plate").is_none());
    let with = keyed(&data, "coal", true, false, true);
    assert!(shade_of(&data, &with, "iron-plate").is_some());
    // Not at another quality.
    let mut other = with.clone();
    if let Some(key) = &mut other.key {
        key.default_quality = false;
    }
    assert!(shade_of(&data, &other, "iron-plate").is_none());
    // As a product: what is left of burnt fuel.
    let left = keyed(&data, "depleted-uranium-fuel-cell", false, true, true);
    let plain = keyed(&data, "depleted-uranium-fuel-cell", false, true, false);
    assert!(listed_recipes(&data, &left).len() > listed_recipes(&data, &plain).len());
}

#[test]
fn items_without_an_enabled_recipe_need_show_hidden() {
    let mut data = vanilla();
    let gear = item(&data, "iron-gear-wheel");
    let uses: Vec<_> = data[gear]
        .consumption_recipes
        .iter()
        .chain(data[gear].production_recipes.iter())
        .collect();
    for id in uses {
        data[id].set_enabled(false);
    }
    let mut filters = Filters {
        ignore_assembler: true,
        ..Filters::default()
    };
    assert!(!listed_items(&data, &filters, None).contains(&gear));
    filters.show_hidden = true;
    assert!(listed_items(&data, &filters, None).contains(&gear));
    filters.ignore_assembler = false;
    assert!(!listed_items(&data, &filters, None).contains(&gear));
}

#[test]
fn a_requested_list_limits_the_items() {
    let data = vanilla();
    let wanted = [item(&data, "iron-plate")];
    let found = listed_items(&data, &Filters::default(), Some(&wanted));
    assert_eq!(found, wanted);
}

#[test]
fn an_empty_group_gives_way_to_the_leftmost_filled_one() {
    let data = vanilla();
    let group = recipe_groups(&data, false)[0];
    let entry = Entry {
        object: Object::Recipe(recipe(&data, "iron-plate")),
        shade: Shade::Default,
    };
    let list = |filled: bool| GroupList {
        group,
        rows: if filled { vec![vec![entry]] } else { Vec::new() },
    };
    let lists = [list(true), list(true), list(false), list(true), list(true)];
    assert_eq!(working_group(&lists, 1), 1);
    assert_eq!(working_group(&lists, 2), 0);
    let lists = [list(false), list(false), list(true), list(true)];
    assert_eq!(working_group(&lists, 0), 3);
    let lists = [list(false), list(false)];
    assert_eq!(working_group(&lists, 1), 1);
}

#[test]
fn the_bottom_buttons_follow_the_item_and_the_side() {
    let data = vanilla();
    let plate = Some((item(&data, "iron-plate"), true));
    let both = recipe_controls(&data, plate, Connect::Disconnected, false);
    assert!(both.source && both.passthrough && both.output && both.grid);
    let none = recipe_controls(&data, None, Connect::Disconnected, false);
    assert!(!none.source && !none.passthrough && !none.output && none.grid);
}
