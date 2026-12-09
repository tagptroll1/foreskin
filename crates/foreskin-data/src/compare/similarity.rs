//! Row colors of the shared lists: equal, close enough, different.

use super::{Entry, Match};
use crate::model::{DataCache, DataObject, EntityId, ItemId, ModuleId, QualityId, RecipeId};

fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn status(similar_internals: bool, similar_names: bool) -> Match {
    match (similar_internals, similar_names) {
        (true, true) => Match::Equal,
        (true, false) => Match::Similar,
        (false, _) => Match::Different,
    }
}

/// Only the friendly names count.
pub(super) fn names_status(left: &Entry, right: &Entry) -> Match {
    status(true, same_name(&left.friendly_name, &right.friendly_name))
}

pub(super) fn item(lc: &DataCache, l: ItemId, rc: &DataCache, r: ItemId) -> Match {
    let (l, r) = (&lc[l], &rc[r]);
    status(
        l.available == r.available,
        same_name(l.friendly_name(), r.friendly_name()),
    )
}

pub(super) fn quality(lc: &DataCache, l: QualityId, rc: &DataCache, r: QualityId) -> Match {
    let (l, r) = (&lc[l], &rc[r]);
    let internals = l.available == r.available && l.level == r.level && l.next_probability == r.next_probability;
    status(internals, same_name(l.friendly_name(), r.friendly_name()))
}

pub(super) fn beacon(lc: &DataCache, l: EntityId, rc: &DataCache, r: EntityId) -> Match {
    let (l, r) = (&lc[l], &rc[r]);
    status(
        l.module_slots == r.module_slots,
        same_name(l.friendly_name(), r.friendly_name()),
    )
}

/// The speed bonus is compared twice and pollution not at all in C#; the result is the same
/// as comparing the four that count.
pub(super) fn module(lc: &DataCache, l: ModuleId, rc: &DataCache, r: ModuleId) -> Match {
    let (l, r) = (&lc[l], &rc[r]);
    let internals = l.productivity_bonus(0) == r.productivity_bonus(0)
        && l.speed_bonus(0) == r.speed_bonus(0)
        && l.consumption_bonus(0) == r.consumption_bonus(0)
        && l.quality_bonus(0) == r.quality_bonus(0);
    status(internals, same_name(l.friendly_name(), r.friendly_name()))
}

/// Recipes are close enough when ingredients and products agree up to one common scale
/// (1A+2B->3C is like 2A+4B->6C, the scale being the ratio of the crafting times), and equal
/// when the amounts are the same and the names too.
pub(super) fn recipe(lc: &DataCache, l: RecipeId, rc: &DataCache, r: RecipeId) -> Match {
    let (l, r) = (&lc[l], &rc[r]);
    let mut similar = l.ingredients.len() == r.ingredients.len()
        && l.products.len() == r.products.len()
        && l.available == r.available;
    let mut exact = similar;
    // C# divides, so two zero times or amounts give NaN and never match; here equal values do.
    let scale = if l.time == r.time { 1.0 } else { r.time / l.time };
    let scaled = |l: f64, r: f64| (l == r && scale == 1.0) || (scale * l / r - 1.0).abs() < 0.001;
    if similar {
        for ingredient in &l.ingredients {
            let name = lc[ingredient.item].name();
            let other = r.ingredients.iter().find(|i| rc[i.item].name() == name);
            similar = similar && other.is_some_and(|o| scaled(ingredient.amount, o.amount));
            exact = exact && similar && other.is_some_and(|o| ingredient.amount == o.amount);
        }
        for product in &l.products {
            if similar {
                let name = lc[product.item].name();
                let other = r.products.iter().find(|p| rc[p.item].name() == name);
                similar = other.is_some_and(|o| scaled(product.amount, o.amount));
                exact = exact && similar && other.is_some_and(|o| product.amount == o.amount);
            }
        }
    }
    status(similar, same_name(l.friendly_name(), r.friendly_name()) && exact)
}
