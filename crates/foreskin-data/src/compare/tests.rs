use std::path::PathBuf;
use std::sync::OnceLock;

use super::*;
use crate::load::{LoadOptions, Preset, load_preset};
use crate::model::test_support::smelting;

fn bundled(name: &str) -> &'static DataCache {
    static VANILLA: OnceLock<DataCache> = OnceLock::new();
    static SPACE_AGE: OnceLock<DataCache> = OnceLock::new();
    let (cell, name) = match name {
        "vanilla" => (&VANILLA, "Factorio 2.0 Vanilla"),
        _ => (&SPACE_AGE, "Factorio 2.0 Space Age"),
    };
    cell.get_or_init(|| {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/presets");
        let options = LoadOptions {
            load_icons: false,
            filter_recipes: true,
        };
        load_preset(&Preset::new(name, dir), options, |_, _| {}).unwrap()
    })
}

fn names(entries: &[Entry]) -> Vec<&str> {
    entries.iter().map(|e| e.name.as_str()).collect()
}

#[test]
fn a_preset_compared_with_itself_has_no_differences() {
    for name in ["vanilla", "space-age"] {
        let cache = bundled(name);
        let comparison = compare_presets(cache, cache);
        assert!(comparison.is_identical(), "{name}");
        for category in Category::ALL {
            let section = comparison.section(category);
            assert!(section.left_only.is_empty() && section.right_only.is_empty());
        }
        assert!(comparison.section(Category::Recipes).both.len() > 100);
    }
}

#[test]
fn vanilla_and_space_age_differ_in_mods_and_qualities() {
    let comparison = compare_presets(bundled("vanilla"), bundled("space-age"));
    assert!(!comparison.is_identical());

    let mods = comparison.section(Category::Mods);
    assert!(mods.left_only.is_empty());
    let right = names(&mods.right_only);
    for expected in ["elevated-rails_2.0.76", "quality_2.0.76", "space-age_2.0.76"] {
        assert!(right.contains(&expected), "{right:?}");
    }
    let base = mods.both.iter().find(|p| p.left.name == "base_2.0.76").unwrap();
    assert_eq!(base.status, Match::Equal);

    // Vanilla only has the hidden baseline tiers.
    let qualities = comparison.section(Category::Qualities);
    assert!(names(&qualities.right_only).contains(&"legendary"));
    assert!(qualities.both.iter().any(|p| p.left.name == "normal"));
}

#[test]
fn vanilla_and_space_age_differ_in_objects() {
    let comparison = compare_presets(bundled("vanilla"), bundled("space-age"));
    assert!(names(&comparison.section(Category::Assemblers).right_only).contains(&"foundry"));
    assert!(names(&comparison.section(Category::Items).right_only).contains(&"tungsten-plate"));
    assert!(
        comparison
            .section(Category::Items)
            .both
            .iter()
            .any(|p| p.left.name == "iron-plate")
    );
    assert!(
        comparison
            .section(Category::Recipes)
            .both
            .iter()
            .any(|p| p.left.name == "iron-plate")
    );
}

#[test]
fn the_shared_lists_put_available_objects_first_then_sort_by_name() {
    let comparison = compare_presets(bundled("vanilla"), bundled("space-age"));
    let items = comparison.section(Category::Items);
    let key = |p: &Pair| {
        (
            std::cmp::Reverse(p.left.available || p.right.available),
            p.left.name.clone(),
        )
    };
    assert!(items.both.windows(2).all(|w| key(&w[0]) <= key(&w[1])));
}

fn recipe_status(change: impl FnOnce(&mut crate::model::Recipe)) -> Match {
    let left = smelting();
    let mut right = smelting();
    change(&mut right.cache[right.recipe]);
    let comparison = compare_presets(&left.cache, &right.cache);
    let pair = &comparison.section(Category::Recipes).both;
    pair.iter().find(|p| p.left.name == "iron-plate").unwrap().status
}

#[test]
fn identical_recipes_are_equal() {
    assert_eq!(recipe_status(|_| {}), Match::Equal);
}

#[test]
fn recipes_with_the_same_ratio_are_close_enough() {
    // 1 ore -> 1 plate in time t is like 2 ore -> 2 plate in time 2t.
    let status = recipe_status(|recipe| {
        recipe.time *= 2.0;
        recipe.ingredients[0].amount *= 2.0;
        recipe.products[0].amount *= 2.0;
    });
    assert_eq!(status, Match::Similar);
}

#[test]
fn recipes_with_other_amounts_differ() {
    assert_eq!(recipe_status(|r| r.ingredients[0].amount += 1.0), Match::Different);
    assert_eq!(recipe_status(|r| r.available = !r.available), Match::Different);
}

#[test]
fn a_renamed_recipe_with_the_same_values_is_close_enough() {
    let status = recipe_status(|recipe| *recipe = renamed(recipe));
    assert_eq!(status, Match::Similar);
}

fn renamed(recipe: &crate::model::Recipe) -> crate::model::Recipe {
    let mut copy = recipe.clone();
    copy.base = crate::model::ObjectBase::new("iron-plate", "Steel plate", "a");
    copy
}

#[test]
fn mods_with_another_version_are_different() {
    let mut left = smelting();
    let mut right = smelting();
    right.cache.included_mods_mut().insert("base", "2.0.1".to_string());
    left.cache.included_mods_mut().insert("base", "2.0.0".to_string());
    let comparison = compare_presets(&left.cache, &right.cache);
    let mods = comparison.section(Category::Mods);
    assert_eq!(mods.both.len(), 1);
    assert_eq!(mods.both[0].status, Match::Different);
}

#[test]
fn percent_text_follows_the_net_format() {
    assert_eq!(details::percent(0.2), "%20");
    assert_eq!(details::percent(-0.5), "-%50");
    assert_eq!(details::percent(-0.0), "%0");
}
