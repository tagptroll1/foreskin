//! The list entries and their hover texts (`PresetComparatorForm.ListView_StartHover`).

use super::Entry;
use crate::model::{DataCache, DataObject, EntityId, ItemId, ModuleId, QualityId, RecipeId};

fn entry(name: &str, friendly_name: &str, available: bool, details: String) -> Entry {
    Entry {
        name: name.to_string(),
        friendly_name: friendly_name.to_string(),
        available,
        details,
    }
}

pub(super) fn item(cache: &DataCache, id: ItemId) -> Entry {
    let item = &cache[id];
    entry(item.name(), item.friendly_name(), item.available, String::new())
}

pub(super) fn quality(cache: &DataCache, id: QualityId) -> Entry {
    let quality = &cache[id];
    entry(
        quality.name(),
        quality.friendly_name(),
        quality.available,
        String::new(),
    )
}

pub(super) fn recipe(cache: &DataCache, id: RecipeId) -> Entry {
    let recipe = &cache[id];
    let list = |parts: Vec<String>| parts.join(", ");
    let ingredients = list(
        recipe
            .ingredients
            .iter()
            .map(|i| format!("{} x {}", i.amount, cache[i.item].friendly_name()))
            .collect(),
    );
    let products = list(
        recipe
            .products
            .iter()
            .map(|p| format!("{} x {}", p.amount, cache[p.item].friendly_name()))
            .collect(),
    );
    let details = format!(
        "{}\n   Time:         {}s\n   Ingredients:  {ingredients}\n   Products:     {products}",
        recipe.friendly_name(),
        recipe.time
    );
    entry(recipe.name(), recipe.friendly_name(), recipe.available, details)
}

/// Assemblers, miners and power producers.
pub(super) fn machine(cache: &DataCache, id: EntityId) -> Entry {
    let entity = &cache[id];
    let details = format!(
        "{}\n   Speed:         {}x\n   Module Slots:  {}",
        entity.friendly_name(),
        entity.speed(cache.default_quality()),
        entity.module_slots
    );
    entry(
        entity.name(),
        entity.friendly_name(),
        cache.is_entity_available(id),
        details,
    )
}

pub(super) fn beacon(cache: &DataCache, id: EntityId) -> Entry {
    let entity = &cache[id];
    let details = format!("{}\n   Module Slots:  {}", entity.friendly_name(), entity.module_slots);
    entry(
        entity.name(),
        entity.friendly_name(),
        cache.is_entity_available(id),
        details,
    )
}

/// `ToString("%0")`: a percent sign, then the value in percent without decimals.
pub(super) fn percent(value: f64) -> String {
    let rounded = (value * 100.0).round();
    // No "-0".
    if rounded == 0.0 {
        "%0".to_string()
    } else if rounded < 0.0 {
        format!("-%{}", -rounded)
    } else {
        format!("%{rounded}")
    }
}

pub(super) fn module(cache: &DataCache, id: ModuleId) -> Entry {
    let module = &cache[id];
    // The C# text has no line break between the pollution and quality lines.
    let details = format!(
        "{}\n   Productivity bonus: {}\n   Speed bonus:        {}\n   Efficiency bonus:   {}\n   Pollution bonus:    {}   Quality bonus:      {}",
        module.friendly_name(),
        percent(module.productivity_bonus(0)),
        percent(module.speed_bonus(0)),
        percent(-module.consumption_bonus(0)),
        percent(module.pollution_bonus(0)),
        percent(module.quality_bonus(0)),
    );
    entry(
        module.name(),
        module.friendly_name(),
        cache.is_module_available(id),
        details,
    )
}
