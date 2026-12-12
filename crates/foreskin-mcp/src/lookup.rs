//! Internal names and ids from tool arguments to data and graph ids, with errors that tell
//! the model what to do instead.

use foreskin_data::model::{DataCache, DataObject, EntityId, ItemId, ModuleId, QualityId, RecipeId};
use foreskin_graph::links::LinkId;
use foreskin_graph::nodes::{NodeId, NodeKind, RecipeNode};
use foreskin_graph::quality::{ItemQualityPair, ModuleQualityPair};
use foreskin_graph::session::Session;
use serde_json::Value;

use crate::args::Args;

pub(crate) fn item(data: &DataCache, name: &str) -> Result<ItemId, String> {
    data.items()
        .get(name)
        .copied()
        .ok_or_else(|| format!("Unknown item '{name}'. Use search_items to find internal names."))
}

pub(crate) fn recipe(data: &DataCache, name: &str) -> Result<RecipeId, String> {
    data.recipes()
        .get(name)
        .copied()
        .ok_or_else(|| format!("Unknown recipe '{name}'. Use search_recipes to find internal names."))
}

/// The quality named, the preset's default one when `None`.
pub(crate) fn quality(data: &DataCache, name: Option<&str>) -> Result<QualityId, String> {
    let Some(name) = name else {
        return Ok(data.default_quality());
    };
    let found = data.qualities().get(name).copied();
    found.ok_or_else(|| {
        let known: Vec<&str> = data.qualities().keys().collect();
        format!("Unknown quality '{name}'. Available: {}", known.join(", "))
    })
}

/// `item` (required) and `quality` (optional) of `args`.
pub(crate) fn item_pair(data: &DataCache, args: Args, key: &str) -> Result<ItemQualityPair, String> {
    let item = item(data, args.required_str(key)?)?;
    Ok(ItemQualityPair::new(item, quality(data, args.str("quality")?)?))
}

pub(crate) fn node(session: &Session, id: i64) -> Result<NodeId, String> {
    i32::try_from(id)
        .ok()
        .map(NodeId)
        .filter(|&id| session.graph().node(id).is_some())
        .ok_or_else(|| format!("No node with id {id}. Use get_graph to see the node ids."))
}

pub(crate) fn link(session: &Session, id: i64) -> Result<LinkId, String> {
    u32::try_from(id)
        .ok()
        .map(LinkId)
        .filter(|&id| session.graph().link(id).is_some())
        .ok_or_else(|| format!("No link with id {id}. Use get_graph to see the link ids."))
}

pub(crate) fn recipe_node(session: &Session, id: NodeId) -> Result<&RecipeNode, String> {
    match session.graph().node(id).map(|node| node.kind()) {
        Some(NodeKind::Recipe(recipe)) => Ok(recipe),
        _ => Err(format!("Node {} is not a recipe node", id.0)),
    }
}

/// Picks `name` out of `allowed`, or says what is allowed.
pub(crate) fn choose<T: Copy + PartialEq>(
    data: &DataCache,
    what: &str,
    name: &str,
    allowed: &[T],
    name_of: impl Fn(&DataCache, T) -> &str,
) -> Result<T, String> {
    allowed
        .iter()
        .copied()
        .find(|&value| name_of(data, value) == name)
        .ok_or_else(|| {
            let names: Vec<&str> = allowed.iter().map(|&value| name_of(data, value)).collect();
            format!("{what} '{name}' is not allowed here. Allowed: {}", list(&names))
        })
}

/// `a, b, c`, or `none`.
pub(crate) fn list(names: &[&str]) -> String {
    if names.is_empty() {
        return "none".into();
    }
    names.join(", ")
}

pub(crate) fn entity_name(data: &DataCache, entity: EntityId) -> &str {
    data[entity].name()
}

pub(crate) fn module_name(data: &DataCache, module: ModuleId) -> &str {
    data[module].name()
}

pub(crate) fn item_name(data: &DataCache, item: ItemId) -> &str {
    data[item].name()
}

/// `[{name, quality?}]` module lists, checked against `allowed` and the slot count.
pub(crate) fn modules(
    data: &DataCache,
    key: &str,
    values: &[Value],
    allowed: &[ModuleId],
    slots: i32,
) -> Result<Vec<ModuleQualityPair>, String> {
    let count = values.len();
    if count as i64 > i64::from(slots) {
        return Err(format!("'{key}' has {count} modules, but there are only {slots} slots"));
    }
    values
        .iter()
        .map(|value| {
            let module = value
                .as_object()
                .map(Args)
                .ok_or_else(|| format!("'{key}' entries must be objects with a 'name'"))?;
            let id = choose(data, "Module", module.required_str("name")?, allowed, module_name)?;
            Ok(ModuleQualityPair::new(id, quality(data, module.str("quality")?)?))
        })
        .collect()
}
