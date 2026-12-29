//! What the recipe editor offers, and which entries are marked selected or red.

use foreskin_data::model::{DataCache, DataObject, EntityId, EntityKind, ItemId, ModuleId, QualityId, RecipeId};
use foreskin_graph::graph::Graph;
use foreskin_graph::nodes::RecipeNode;
use foreskin_graph::quality::ModuleQualityPair;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Plain,
    /// Orange.
    Selected,
    /// Red.
    Issue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice<T> {
    pub value: T,
    pub mark: Mark,
}

fn marked<T>(value: T, selected: bool, issue: bool) -> Choice<T> {
    let mark = if selected {
        Mark::Selected
    } else if issue {
        Mark::Issue
    } else {
        Mark::Plain
    };
    Choice { value, mark }
}

pub fn assemblers(data: &DataCache, node: &RecipeNode, quality: QualityId) -> Vec<Choice<EntityId>> {
    let selected = node.selected_assembler();
    data[node.recipe().recipe]
        .assemblers
        .iter()
        .filter(|&a| data[a].enabled())
        .map(|a| {
            let is_selected = a == selected.assembler && quality == selected.quality;
            marked(a, is_selected, data[a].is_missing || !data.is_entity_available(a))
        })
        .collect()
}

/// The fuels of the assembler that something can make.
pub fn fuels(data: &DataCache, node: &RecipeNode) -> Vec<Choice<ItemId>> {
    let made = |recipe: RecipeId| data[recipe].enabled() && data[recipe].assemblers.iter().any(|a| data[a].enabled());
    let obtainable = |recipe: RecipeId| {
        data[recipe].available && data[recipe].assemblers.iter().any(|a| data.is_entity_available(a))
    };
    data[node.assembler()]
        .fuels
        .iter()
        .filter(|&fuel| data[fuel].production_recipes.iter().any(made))
        .map(|fuel| {
            let item = &data[fuel];
            let issue = item.is_missing || !item.available || !item.production_recipes.iter().any(obtainable);
            marked(fuel, node.fuel() == Some(fuel), issue)
        })
        .collect()
}

fn by_name(data: &DataCache, mut modules: Vec<ModuleId>) -> Vec<ModuleId> {
    modules.sort_by_key(|&m| data[m].base().lower_friendly_name());
    modules
}

fn assembler_module_ids(data: &DataCache, node: &RecipeNode) -> Vec<ModuleId> {
    let assembler = &data[node.assembler()];
    if !assembler.assembler().is_some_and(|a| a.allow_modules) {
        return Vec::new();
    }
    let modules = data[node.recipe().recipe]
        .assembler_modules
        .iter()
        .filter(|&m| assembler.modules.contains(m) && data[m].enabled())
        .collect();
    by_name(data, modules)
}

/// A machine that takes no module effects (burner mining drill) gains nothing from beacons,
/// whatever its prototype says.
fn takes_beacons(data: &DataCache, node: &RecipeNode) -> bool {
    let assembler = &data[node.assembler()];
    !assembler.modules.is_empty() && assembler.assembler().is_some_and(|a| a.allow_beacons)
}

fn beacon_module_ids(data: &DataCache, node: &RecipeNode) -> Vec<ModuleId> {
    let Some(beacon) = node.beacon().filter(|_| takes_beacons(data, node)) else {
        return Vec::new();
    };
    let modules = data[node.recipe().recipe]
        .beacon_modules
        .iter()
        .filter(|&m| data[beacon.beacon].modules.contains(m) && data[m].enabled())
        .collect();
    by_name(data, modules)
}

fn options(data: &DataCache, ids: Vec<ModuleId>) -> Vec<Choice<ModuleId>> {
    ids.into_iter()
        .map(|m| marked(m, false, !data.is_module_available(m)))
        .collect()
}

pub fn assembler_module_options(data: &DataCache, node: &RecipeNode) -> Vec<Choice<ModuleId>> {
    options(data, assembler_module_ids(data, node))
}

pub fn beacon_module_options(data: &DataCache, node: &RecipeNode) -> Vec<Choice<ModuleId>> {
    options(data, beacon_module_ids(data, node))
}

fn selected(
    data: &DataCache,
    modules: &[ModuleQualityPair],
    slots: i32,
    fits: impl Fn(ModuleId) -> bool,
) -> Vec<Choice<ModuleQualityPair>> {
    modules
        .iter()
        .enumerate()
        .map(|(index, &pair)| {
            let module = &data[pair.module];
            let issue = module.is_missing
                || !data.is_module_available(pair.module)
                || !module.enabled()
                || !fits(pair.module)
                || index as i64 >= i64::from(slots);
            marked(pair, false, issue)
        })
        .collect()
}

pub fn selected_assembler_modules(data: &DataCache, node: &RecipeNode) -> Vec<Choice<ModuleQualityPair>> {
    let assembler = &data[node.assembler()];
    let recipe = &data[node.recipe().recipe];
    selected(data, node.assembler_modules(), assembler.module_slots, |m| {
        recipe.assembler_modules.contains(m) && assembler.modules.contains(m)
    })
}

/// The module slots of the selected beacon, 0 without one.
pub fn beacon_slots(data: &DataCache, node: &RecipeNode) -> i32 {
    node.beacon().map_or(0, |b| data[b.beacon].module_slots)
}

pub fn selected_beacon_modules(data: &DataCache, node: &RecipeNode) -> Vec<Choice<ModuleQualityPair>> {
    let fitting = beacon_module_ids(data, node);
    selected(data, node.beacon_modules(), beacon_slots(data, node), |m| {
        fitting.contains(&m)
    })
}

/// Beacons that take some module of the recipe; none if the assembler takes no beacons.
pub fn beacons(data: &DataCache, node: &RecipeNode, quality: QualityId) -> Vec<Choice<EntityId>> {
    if !takes_beacons(data, node) {
        return Vec::new();
    }
    let recipe = &data[node.recipe().recipe];
    data.beacons()
        .values()
        .copied()
        .filter(|&b| data[b].enabled() && recipe.beacon_modules.iter().any(|m| data[b].modules.contains(m)))
        .map(|b| {
            let is_selected = node.beacon().is_some_and(|s| s.beacon == b && s.quality == quality);
            marked(b, is_selected, data[b].is_missing || !data.is_entity_available(b))
        })
        .collect()
}

pub fn shows_assembler_modules(data: &DataCache, node: &RecipeNode) -> bool {
    data[node.assembler()].module_slots > 0 && !assembler_module_ids(data, node).is_empty()
}

pub fn shows_beacon_modules(data: &DataCache, node: &RecipeNode) -> bool {
    beacon_slots(data, node) > 0 && !beacon_module_ids(data, node).is_empty()
}

pub fn shows_neighbours(data: &DataCache, node: &RecipeNode) -> bool {
    data[node.assembler()].kind == EntityKind::Reactor
}

pub fn shows_extra_productivity(graph: &Graph, data: &DataCache, node: &RecipeNode) -> bool {
    data[node.recipe().recipe].has_productivity_research
        || data[node.assembler()].kind == EntityKind::Miner
        || graph.enable_extra_productivity_for_non_miners
}
