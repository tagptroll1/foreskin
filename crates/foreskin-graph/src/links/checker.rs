//! Whether an item can flow between two nodes, and the fluid temperatures around a node
//! (`LinkChecker.cs`).

use std::collections::HashSet;

use foreskin_data::model::{DataCache, FRange, ItemId};

use super::LinkType;
use crate::graph::Graph;
use crate::nodes::{NodeId, NodeKind};
use crate::quality::ItemQualityPair;

/// Whether `supplier` puts out `item`, `consumer` takes it, and, for a temperature dependent
/// fluid, every temperature produced upstream is accepted downstream. False for unknown nodes.
pub fn is_possible_connection(
    data: &DataCache,
    graph: &Graph,
    item: ItemQualityPair,
    supplier: NodeId,
    consumer: NodeId,
) -> bool {
    let supplies = graph.node(supplier).is_some_and(|n| n.outputs().contains(&item));
    let consumes = graph.node(consumer).is_some_and(|n| n.inputs().contains(&item));
    if !supplies || !consumes {
        return false;
    }
    let fluid_data = data[item.item].fluid.as_ref();
    if !fluid_data.is_some_and(|f| f.is_temperature_dependent) {
        return true;
    }

    let fluid = Some(item.item);
    let supplied = temperature_range(data, graph, fluid, Some(supplier), LinkType::Output, true);
    let accepted = temperature_range(data, graph, fluid, Some(consumer), LinkType::Input, true);
    supplied.ignore || accepted.ignore || accepted.contains_range(supplied)
}

/// The temperatures of `fluid` around `node`, looking through passthrough nodes.
///
/// `LinkType::Input` looks at the consumers below: the range every one of them accepts, which
/// may be inverted (nothing satisfies it). `LinkType::Output` looks at the suppliers above:
/// the span of the temperatures they produce, all of which a consumer has to accept.
///
/// With `include_self` the node's own temperatures count, and the search ends there unless it
/// is a passthrough. Without, the node is only the starting point, as when checking what
/// reaches a temperature dependent fuel burner. The range is ignored if nothing limits it.
pub fn temperature_range(
    data: &DataCache,
    graph: &Graph,
    fluid: Option<ItemId>,
    node: Option<NodeId>,
    direction: LinkType,
    include_self: bool,
) -> FRange {
    let (mut min, mut max) = match direction {
        LinkType::Input => (f64::NEG_INFINITY, f64::INFINITY),
        LinkType::Output => (f64::INFINITY, f64::NEG_INFINITY),
    };
    let mut limited = false;

    let mut visited = HashSet::new();
    let mut pending: Vec<NodeId> = node.into_iter().collect();
    while let Some(id) = pending.pop() {
        let Some(current) = graph.node(id) else { continue };
        if !visited.insert(id) {
            continue;
        }
        let is_start = Some(id) == node;

        if matches!(current.kind(), NodeKind::Passthrough(_)) || (is_start && !include_self) {
            let neighbours: Vec<NodeId> = match direction {
                LinkType::Input => current.output_links().iter().map(|&l| graph[l].consumer()).collect(),
                LinkType::Output => current.input_links().iter().map(|&l| graph[l].supplier()).collect(),
            };
            pending.extend(
                neighbours
                    .into_iter()
                    .filter(|&n| matches!(graph[n].kind(), NodeKind::Recipe(_) | NodeKind::Passthrough(_))),
            );
        }

        let NodeKind::Recipe(recipe_node) = current.kind() else {
            continue;
        };
        if is_start && !include_self {
            continue;
        }
        let recipe = &data[recipe_node.recipe().recipe];
        match direction {
            LinkType::Input => {
                // The fluid may be missing from the recipe when it is fuel or fuel remains.
                let accepted = fluid
                    .and_then(|f| recipe.ingredient(f))
                    .map(|i| i.temperature)
                    .or_else(|| {
                        let assembler = &data[recipe_node.assembler()];
                        assembler
                            .is_temperature_fluid_burner
                            .then_some(assembler.fluid_fuel_temperature_range)
                    });
                if let Some(range) = accepted {
                    min = min.max(range.min);
                    max = max.min(range.max);
                    limited = true;
                }
            }
            LinkType::Output => {
                if let Some(product) = fluid.and_then(|f| recipe.product(f)) {
                    min = min.min(product.temperature);
                    max = max.max(product.temperature);
                    limited = true;
                }
            }
        }
    }

    if limited {
        FRange::new(min, max)
    } else {
        FRange::ignored()
    }
}

#[cfg(test)]
mod tests;
