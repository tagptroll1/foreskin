//! The flow solver (`Models/Solver/*`): the factory as a system of linear constraints, solved
//! by HiGHS (C#: OR-Tools GLOP). [`ProductionSolver`] builds the model, `Graph::optimize` feeds
//! it and applies the result.

mod model;
mod optimise;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::fmt;

use model::{LpModel, VarId};

pub use model::LpFailure;
pub use optimise::SolveError;

use crate::links::LinkId;
use crate::nodes::NodeId;

/// Flow per second of every node and link of a solved model.
#[derive(Debug, Clone, Default)]
pub struct Solution {
    nodes: HashMap<NodeId, f64>,
    links: HashMap<LinkId, f64>,
}

impl Solution {
    /// The solved rate of a node; 0 for a node that was not part of the model.
    pub fn actual_rate(&self, node: NodeId) -> f64 {
        self.nodes.get(&node).copied().unwrap_or(0.0)
    }

    /// The solved flow of a link; 0 for a link that was not part of the model.
    pub fn throughput(&self, link: LinkId) -> f64 {
        self.links.get(&link).copied().unwrap_or(0.0)
    }
}

/// A link as the solver sees it. The consumer only names the variable.
#[derive(Debug, Clone, Copy)]
pub struct LinkRef {
    pub id: LinkId,
    pub consumer: NodeId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum VarKey {
    Node(NodeId),
    NodeError(NodeId),
    Link(LinkId),
    /// Surplus of an item a node makes more of than its links take.
    Overflow(NodeId, u64),
}

/// Builds the model of one group of connected nodes.
///
/// Variables are the rate of each node, the flow of each link, an error per target and an
/// overflow per item that a recipe, spoil or plant node may make too much of. Everything is
/// `>= 0`. Nodes carry no names of their own, so the caller labels them for the model dump.
#[derive(Debug)]
pub struct ProductionSolver {
    /// Multiplies the cost of low priority recipe nodes.
    pub low_priority_multiplier: f64,
    /// Reward for the rate of automatic consumers; 0 unless output nodes are pulled.
    output_objective: f64,
    /// Cost of a building, so that fewer are preferred, but not over oversupply or errors.
    factory_objective: f64,
    /// Cost of oversupply. It must be high enough that the solver does not zero every recipe
    /// and call what they make oversupply, even for an item that is made very slowly.
    overflow_objective: f64,
    /// Errors are to be avoided at all costs.
    error_objective: f64,

    model: LpModel,
    variables: HashMap<VarKey, VarId>,
    /// Items are told apart by label only to number overflow variables.
    items: HashMap<String, u64>,
    node_labels: HashMap<NodeId, String>,
    /// Every node added, so the solution holds all of them even without links.
    nodes: Vec<NodeId>,
    links: Vec<LinkId>,
    counter: u32,
}

impl ProductionSolver {
    /// `min_recipe_out_rate` is the maximum output imbalance: one deuterium cell makes
    /// 120,000 MJ of heat and is thus used at about 1/120000 per second.
    pub fn new(
        pull_output_nodes: bool,
        pull_power: f64,
        min_recipe_out_rate: f64,
        low_priority_multiplier: f64,
    ) -> Self {
        let scale = f64::min(1e-3, min_recipe_out_rate);
        Self::with_objectives(
            pull_output_nodes,
            pull_power,
            1e-2,
            1e-1 / scale,
            1e2 / scale,
            low_priority_multiplier,
        )
    }

    pub fn with_objectives(
        pull_output_nodes: bool,
        output_objective: f64,
        factory_objective: f64,
        overflow_objective: f64,
        error_objective: f64,
        low_priority_multiplier: f64,
    ) -> Self {
        Self {
            low_priority_multiplier,
            output_objective: if pull_output_nodes { output_objective } else { 0.0 },
            factory_objective,
            overflow_objective,
            error_objective,
            model: LpModel::default(),
            variables: HashMap::new(),
            items: HashMap::new(),
            node_labels: HashMap::new(),
            nodes: Vec::new(),
            links: Vec::new(),
            counter: 0,
        }
    }

    /// Adds a node without any cost: other nodes dictate its flow.
    pub fn add_node(&mut self, node: NodeId, label: &str) {
        self.node_labels.insert(node, label.to_string());
        self.variable(VarKey::Node(node));
        self.nodes.push(node);
    }

    /// Adds a recipe node, which costs buildings: `factory_rate` of them per unit of rate.
    /// This prefers the path with the fewest buildings, which may use more source items; that
    /// has its own cost in the buildings that provide them.
    pub fn add_recipe_node(&mut self, node: NodeId, label: &str, factory_rate: f64, low_priority: bool) {
        self.node_labels.insert(node, label.to_string());
        let var = self.variable(VarKey::Node(node));
        self.nodes.push(node);
        let priority = if low_priority {
            self.low_priority_multiplier
        } else {
            1.0
        };
        self.model
            .set_objective(var, self.factory_objective * factory_rate * priority);
    }

    /// Fails if no optimal solution is found: the model is infeasible or unbounded.
    /// Cyclic recipes that do not provide enough have no solution, ones that provide more than
    /// they take leave oversupply (coal liquefaction makes 90 heavy oil for 25). Kovarex
    /// enrichment makes less uranium 238 than it takes (5 for 2): on its own it solves to 0, but
    /// in a bigger graph that leaves no solution. Non-optimal results are not trusted.
    pub fn solve(&mut self) -> Result<Solution, LpFailure> {
        if self.nodes.is_empty() {
            return Ok(Solution::default());
        }
        self.model.solve()?;

        let model = &self.model;
        let value = |key: &VarKey| self.variables.get(key).map_or(0.0, |&v| model.value(v));
        Ok(Solution {
            nodes: self.nodes.iter().map(|&n| (n, value(&VarKey::Node(n)))).collect(),
            links: self.links.iter().map(|&l| (l, value(&VarKey::Link(l)))).collect(),
        })
    }

    /// Makes the node's rate plus its error equal `desired_rate`. The error is 0 unless there
    /// is a conflict, then the rate falls short of the target as little as possible.
    pub fn add_target(&mut self, node: NodeId, desired_rate: f64) {
        let rate = self.variable(VarKey::Node(node));
        let error = self.variable(VarKey::NodeError(node));
        let constraint = self.model.make_constraint(desired_rate, desired_rate);
        self.model.set_coefficient(constraint, rate, 1.0);
        self.model.set_coefficient(constraint, error, 1.0);
        self.model.set_objective(error, self.error_objective);
    }

    /// Rewards the rate of an automatic consumer, if the output nodes are pulled. This
    /// easily makes the model unbounded: any unconstrained chain gets "infinite" output for
    /// "infinite" buildings.
    pub fn add_output_objective(&mut self, node: NodeId) {
        if self.output_objective > 0.0 {
            let rate = self.variable(VarKey::Node(node));
            self.model.set_objective(rate, -self.output_objective);
        }
    }

    /// Forces the node to 0, for passthrough nodes with no inputs or no outputs.
    pub fn set_zero(&mut self, node: NodeId) {
        let rate = self.variable(VarKey::Node(node));
        let constraint = self.model.make_constraint(0.0, 0.0);
        self.model.set_coefficient(constraint, rate, 1.0);
    }

    /// Ties what the node makes of `item` (`rate` per unit of its rate) to what its `links`
    /// take away. With `allow_overflow`, which only recipe, spoil and plant nodes get, a node
    /// may make more than the links take; the surplus is costly. Every other node must match.
    pub fn add_output_ratio(&mut self, node: NodeId, item: &str, links: &[LinkRef], rate: f64, allow_overflow: bool) {
        self.add_io_ratio(node, item, links, rate, allow_overflow);
    }

    /// Ties what the node takes of `item` to what its `links` bring. There is no slack: the
    /// numbers must be equal.
    pub fn add_input_ratio(&mut self, node: NodeId, item: &str, links: &[LinkRef], rate: f64) {
        self.add_io_ratio(node, item, links, rate, false);
    }

    fn add_io_ratio(&mut self, node: NodeId, item: &str, links: &[LinkRef], rate: f64, overflow: bool) {
        let constraint = self.model.make_constraint(0.0, 0.0);
        let rate_var = self.variable(VarKey::Node(node));
        self.model.set_coefficient(constraint, rate_var, rate);
        for link in links {
            let var = self.link_variable(link, item);
            self.model.set_coefficient(constraint, var, -1.0);
        }
        if overflow {
            let next = self.items.len() as u64;
            let item_id = *self.items.entry(item.to_string()).or_insert(next);
            let name = format!("node-overflow:{}:{item}", self.label(node));
            let var = self.variable_named(VarKey::Overflow(node, item_id), || name);
            self.model.set_coefficient(constraint, var, -1.0);
            self.model.set_objective(var, self.overflow_objective);
        }
    }

    fn link_variable(&mut self, link: &LinkRef, item: &str) -> VarId {
        // C# quirk: the consumer is printed as the supplier too.
        let name = format!("link:s({0}):c({0}):{item}", link.consumer.0);
        if !self.variables.contains_key(&VarKey::Link(link.id)) {
            self.links.push(link.id);
        }
        self.variable_named(VarKey::Link(link.id), || name)
    }

    fn variable(&mut self, key: VarKey) -> VarId {
        let name = match key {
            VarKey::Node(node) => format!("node:actual:{}", self.label(node)),
            VarKey::NodeError(node) => format!("node:error:{}", self.label(node)),
            VarKey::Link(_) | VarKey::Overflow(..) => unreachable!("named by their own constructors"),
        };
        self.variable_named(key, || name)
    }

    fn label(&self, node: NodeId) -> String {
        let label = self.node_labels.get(&node).map_or("err", String::as_str);
        format!("{}:{label}", node.0)
    }

    /// The variable of `key`, made on first use. Names get a sequence number to stay unique,
    /// are lowercase and have no spaces.
    fn variable_named(&mut self, key: VarKey, name: impl FnOnce() -> String) -> VarId {
        if let Some(&var) = self.variables.get(&key) {
            return var;
        }
        self.counter += 1;
        let name = format!("{}:{}", name(), self.counter).to_lowercase().replace(' ', "-");
        let var = self.model.make_var(name);
        self.variables.insert(key, var);
        var
    }
}

/// A human-readable description of the constraints and, after a solve, the solution. Useful
/// for debugging.
impl fmt::Display for ProductionSolver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.model, f)
    }
}
