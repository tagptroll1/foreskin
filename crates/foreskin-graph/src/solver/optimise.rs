//! Solving a graph (`Models/Solver/GraphOptimisation.cs`): one model per connected component,
//! with the results written back to the nodes and links.

use std::fmt;

use foreskin_data::model::{DataCache, DataObject};

use super::{LinkRef, LpFailure, ProductionSolver};
use crate::graph::Graph;
use crate::nodes::{NodeId, NodeKind, RateType};
use crate::quality::ItemQualityPair;

/// A connected component that has no optimal solution: all its rates are 0 now.
///
/// Cyclic recipes with "not enough provided" can have none, and pulling output nodes can
/// make a model unbounded.
#[derive(Debug, Clone)]
pub struct SolveError {
    pub nodes: Vec<NodeId>,
    pub failure: LpFailure,
    /// The model, see [`ProductionSolver`]'s `Display`.
    pub model: String,
}

impl fmt::Display for SolveError {
    /// The line C# logs.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Solver failed to find a solution for a connected node group")
    }
}

impl std::error::Error for SolveError {}

impl Graph {
    /// `UpdateNodeValues`: solves unless calculations are paused (`pause_updates`).
    #[must_use = "components without solution are reported here"]
    pub fn update_node_values(&mut self, data: &DataCache) -> Vec<SolveError> {
        if self.pause_updates {
            return Vec::new();
        }
        self.optimize(data)
    }

    /// `OptimizeGraphNodeValues`: solves every connected component with a changed node and
    /// stores the rates in the nodes and links. A component without solution gets rates of 0,
    /// is logged and is returned as an error.
    #[must_use = "components without solution are reported here"]
    pub fn optimize(&mut self, data: &DataCache) -> Vec<SolveError> {
        let mut errors = Vec::new();
        for component in self.connected_components(false) {
            if let Some(error) = self.optimise_component(data, &component) {
                errors.push(error);
            }
        }
        errors
    }

    fn optimise_component(&mut self, data: &DataCache, nodes: &[NodeId]) -> Option<SolveError> {
        let rate_multiplier = self.rate_unit.multiplier();
        let mut min_ratio = 0.1_f64;
        for &id in nodes {
            if let NodeKind::Recipe(recipe) = self[id].kind() {
                min_ratio = min_ratio.min(recipe.min_output_ratio());
            }
        }

        let mut solver = ProductionSolver::new(
            self.pull_output_nodes,
            10_f64.powf(self.pull_output_nodes_power),
            min_ratio,
            10_f64.powf(self.low_priority_power),
        );
        for &id in nodes {
            self.add_constraints(data, &mut solver, id, rate_multiplier);
        }

        let result = solver.solve();
        let error = result.as_ref().err().map(|failure| SolveError {
            nodes: nodes.to_vec(),
            failure: failure.clone(),
            model: solver.to_string(),
        });
        if let Some(error) = &error {
            log::error!("{error}");
            log::debug!("{}: {}\n{}", error, error.failure, error.model);
        }
        let solution = result.unwrap_or_default();

        for &id in nodes {
            self.set_solved_rate(id, solution.actual_rate(id));
            for link in self[id].output_links().to_vec() {
                self.set_link_throughput_per_sec(link, solution.throughput(link));
            }
        }
        error
    }

    /// `BaseNode.AddConstraints`.
    fn add_constraints(&self, data: &DataCache, solver: &mut ProductionSolver, id: NodeId, rate_multiplier: f64) {
        let node = &self[id];
        let label = node.describe(data);
        match node.kind() {
            // Minimise the number of buildings of recipe nodes only; the flow of every other
            // node follows from the rest.
            NodeKind::Recipe(recipe) => {
                let factory_rate = recipe.factory_rate(data, rate_multiplier);
                solver.add_recipe_node(id, &label, factory_rate, recipe.low_priority());
            }
            _ => solver.add_node(id, &label),
        }

        match node.rate_type() {
            RateType::Auto if matches!(node.kind(), NodeKind::Consumer(_)) => solver.add_output_objective(id),
            RateType::Auto => {}
            RateType::Manual => solver.add_target(id, self.desired_rate_per_sec(data, id)),
        }

        // The links into each input must bring exactly what the node takes in.
        for (item, links) in self.group_by_item(node.input_links()) {
            let rate = node.input_rate_for(item).unwrap_or(0.0);
            solver.add_input_ratio(id, &item_label(data, item), &links, rate);
        }

        // Only nodes that can pile up what they make may make more than the links take; it
        // shows as overproduction. For all others the flows must match.
        let may_overflow = matches!(
            node.kind(),
            NodeKind::Recipe(_) | NodeKind::Spoil(_) | NodeKind::Plant(_)
        );
        for (item, links) in self.group_by_item(node.output_links()) {
            let rate = node.output_rate_for(item).unwrap_or(0.0);
            solver.add_output_ratio(id, &item_label(data, item), &links, rate, may_overflow);
        }

        // Without inputs or outputs a passthrough node would be a free source or sink.
        if matches!(node.kind(), NodeKind::Passthrough(_))
            && (node.input_links().is_empty() || node.output_links().is_empty())
        {
            solver.set_zero(id);
        }
    }

    /// Links by their item, in order of first appearance.
    fn group_by_item(&self, links: &[crate::links::LinkId]) -> Vec<(ItemQualityPair, Vec<LinkRef>)> {
        let mut groups: Vec<(ItemQualityPair, Vec<LinkRef>)> = Vec::new();
        for &id in links {
            let link = &self[id];
            let link_ref = LinkRef {
                id,
                consumer: link.consumer(),
            };
            match groups.iter_mut().find(|(item, _)| *item == link.item()) {
                Some((_, group)) => group.push(link_ref),
                None => groups.push((link.item(), vec![link_ref])),
            }
        }
        groups
    }
}

fn item_label(data: &DataCache, item: ItemQualityPair) -> String {
    format!("{} ({})", data[item.item].name(), data[item.quality].name())
}
