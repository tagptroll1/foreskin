//! `search_items` and `search_recipes`: case-insensitive substring search on internal and
//! display names of the open graph's preset.

use foreskin_data::model::{DataCache, DataObject, ItemId, RecipeId};
use serde_json::{Value, json};

use crate::args::Args;
use crate::lookup;
use crate::server::{Server, ToolResult};

const DEFAULT_LIMIT: usize = 25;
const MAX_LIMIT: usize = 500;

/// `id` with its rank: 0 for an exact internal name, 1 for a prefix, 2 for any other match;
/// `None` for no match.
fn rank<T>(query: &str, id: T, name: &str, friendly_name: &str) -> Option<(u8, T)> {
    let name = name.to_lowercase();
    let rank = if name == query {
        0
    } else if name.starts_with(query) {
        1
    } else if name.contains(query) || friendly_name.to_lowercase().contains(query) {
        2
    } else {
        return None;
    };
    Some((rank, id))
}

/// The best `limit` matches by rank, in preset order within a rank.
fn best<T>(mut matches: Vec<(u8, T)>, limit: usize) -> (usize, Vec<T>) {
    matches.sort_by_key(|&(rank, _)| rank);
    let total = matches.len();
    let best = matches.into_iter().take(limit).map(|(_, value)| value).collect();
    (total, best)
}

fn item_visible(data: &DataCache, item: ItemId) -> bool {
    let item = &data[item];
    item.available && item.enabled() && !item.is_missing
}

fn recipe_visible(data: &DataCache, recipe: RecipeId) -> bool {
    let recipe = &data[recipe];
    recipe.available && recipe.enabled() && !recipe.is_missing
}

fn item_json(data: &DataCache, id: ItemId) -> Value {
    let item = &data[id];
    json!({
        "name": item.name(),
        "display_name": item.friendly_name(),
        "fluid": item.is_fluid(),
        "recipes_making_it": item.production_recipes.iter().count(),
        "recipes_using_it": item.consumption_recipes.iter().count(),
        "spoil_result": item.spoil_result.map(|result| data[result].name()),
        "plantable": item.plant_result.is_some(),
    })
}

pub(super) fn search_items(server: &Server, args: Args) -> ToolResult {
    let data = server.graph()?.document.session().data();
    let query = args.required_str("query")?.to_lowercase();
    let limit = args.count("limit", DEFAULT_LIMIT, MAX_LIMIT)?;
    let hidden = args.bool("include_hidden")?.unwrap_or(false);
    let matches = data
        .items()
        .values()
        .copied()
        .filter(|&id| hidden || item_visible(data, id))
        .filter_map(|id| rank(&query, id, data[id].name(), data[id].friendly_name()))
        .collect();
    let (total, items) = best(matches, limit);
    let items: Vec<Value> = items.into_iter().map(|id| item_json(data, id)).collect();
    Ok(json!({"total_matches": total, "items": items}))
}

fn recipe_json(data: &DataCache, id: RecipeId) -> Value {
    let recipe = &data[id];
    let ingredients: Vec<Value> = recipe
        .ingredients
        .iter()
        .map(|i| json!({"item": data[i.item].name(), "amount": i.amount}))
        .collect();
    let products: Vec<Value> = recipe
        .products
        .iter()
        .map(|p| json!({"item": data[p.item].name(), "amount": p.amount}))
        .collect();
    let machines: Vec<&str> = recipe
        .assemblers
        .iter()
        .filter(|&assembler| data[assembler].enabled())
        .map(|assembler| data[assembler].name())
        .collect();
    json!({
        "name": recipe.name(),
        "display_name": recipe.friendly_name(),
        "time_s": recipe.time,
        "enabled": recipe.enabled(),
        "ingredients": ingredients,
        "products": products,
        "crafting_machines": machines,
    })
}

pub(super) fn search_recipes(server: &Server, args: Args) -> ToolResult {
    let data = server.graph()?.document.session().data();
    let query = args.str("query")?.unwrap_or("").to_lowercase();
    let item = |key: &str| -> Result<Option<ItemId>, String> {
        args.str(key)?.map(|name| lookup::item(data, name)).transpose()
    };
    let (product, ingredient) = (item("product")?, item("ingredient")?);
    let limit = args.count("limit", DEFAULT_LIMIT, MAX_LIMIT)?;
    let hidden = args.bool("include_hidden")?.unwrap_or(false);
    let matches = data
        .recipes()
        .values()
        .copied()
        .filter(|&id| hidden || recipe_visible(data, id))
        .filter(|&id| product.is_none_or(|item| data[id].product(item).is_some()))
        .filter(|&id| ingredient.is_none_or(|item| data[id].ingredient(item).is_some()))
        .filter_map(|id| rank(&query, id, data[id].name(), data[id].friendly_name()))
        .collect();
    let (total, recipes) = best(matches, limit);
    let recipes: Vec<Value> = recipes.into_iter().map(|id| recipe_json(data, id)).collect();
    Ok(json!({"total_matches": total, "recipes": recipes}))
}
