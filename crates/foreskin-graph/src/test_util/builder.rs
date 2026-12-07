//! Small production graphs from a description (`support/GraphBuilder.cs`).
//!
//! ```text
//! let mut builder = GraphBuilder::new();
//! let ore = builder.add(NodeSpec::supply("Ore"));
//! let smelt = builder.add(NodeSpec::recipe(None).input("Ore", 1.0).output("Plate", 1.0));
//! let plate = builder.add(NodeSpec::consumer("Plate").target(10.0));
//! builder.link(&[ore, smelt, plate]);
//! let built = builder.build();
//! ```

use foreskin_data::model::DataObject;

use super::TestContext;
use crate::graph::Graph;
use crate::nodes::{NodeId, NodeKind, Point, RateType};

#[derive(Debug, Clone)]
enum SpecKind {
    Supply(String),
    Consumer(String),
    Passthrough(String),
    Recipe {
        name: Option<String>,
        inputs: Vec<(String, f32)>,
        outputs: Vec<(String, f32)>,
        efficiency: f64,
    },
}

#[derive(Debug, Clone)]
pub struct NodeSpec {
    kind: SpecKind,
    target: f32,
}

impl NodeSpec {
    fn new(kind: SpecKind) -> Self {
        Self { kind, target: 0.0 }
    }

    pub fn supply(item: &str) -> Self {
        Self::new(SpecKind::Supply(item.to_string()))
    }

    pub fn consumer(item: &str) -> Self {
        Self::new(SpecKind::Consumer(item.to_string()))
    }

    pub fn passthrough(item: &str) -> Self {
        Self::new(SpecKind::Passthrough(item.to_string()))
    }

    /// A one second recipe; without a name it gets a unique one.
    pub fn recipe(name: Option<&str>) -> Self {
        Self::new(SpecKind::Recipe {
            name: name.map(str::to_string),
            inputs: Vec::new(),
            outputs: Vec::new(),
            efficiency: 0.0,
        })
    }

    /// An extra productivity bonus on a recipe (`SetEfficiency`).
    pub fn efficiency(mut self, bonus: f64) -> Self {
        match &mut self.kind {
            SpecKind::Recipe { efficiency, .. } => *efficiency = bonus,
            other => panic!("only recipes have an efficiency: {other:?}"),
        }
        self
    }

    /// Adds an ingredient to a recipe.
    pub fn input(mut self, item: &str, amount: f32) -> Self {
        match &mut self.kind {
            SpecKind::Recipe { inputs, .. } => inputs.push((item.to_string(), amount)),
            other => panic!("only recipes have ingredients: {other:?}"),
        }
        self
    }

    /// Adds a product to a recipe.
    pub fn output(mut self, item: &str, amount: f32) -> Self {
        match &mut self.kind {
            SpecKind::Recipe { outputs, .. } => outputs.push((item.to_string(), amount)),
            other => panic!("only recipes have products: {other:?}"),
        }
        self
    }

    /// A manual rate; zero or less leaves the node automatic.
    pub fn target(mut self, target: f32) -> Self {
        self.target = target;
        self
    }
}

/// A node added to a [`GraphBuilder`].
#[derive(Debug, Clone, Copy)]
pub struct Handle(usize);

#[derive(Default)]
pub struct GraphBuilder {
    specs: Vec<NodeSpec>,
    links: Vec<(Handle, Handle)>,
}

impl GraphBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, spec: NodeSpec) -> Handle {
        self.specs.push(spec);
        Handle(self.specs.len() - 1)
    }

    /// Links each node to the next one, on every item the first puts out and the second takes.
    pub fn link(&mut self, chain: &[Handle]) {
        self.links.extend(chain.windows(2).map(|pair| (pair[0], pair[1])));
    }

    pub fn build(self) -> BuiltData {
        let mut ctx = TestContext::new();
        let mut graph = ctx.graph();
        let nodes: Vec<NodeId> = self
            .specs
            .iter()
            .enumerate()
            .map(|(index, spec)| build_node(&mut ctx, &mut graph, index, spec))
            .collect();

        for (from, to) in self.links {
            let (from, to) = (nodes[from.0], nodes[to.0]);
            let shared: Vec<_> = graph[from]
                .outputs()
                .iter()
                .copied()
                .filter(|item| graph[to].inputs().contains(item))
                .collect();
            for item in shared {
                graph.create_link(&ctx.data, from, to, item).expect("shared item");
            }
        }
        BuiltData { graph, ctx, nodes }
    }
}

fn build_node(ctx: &mut TestContext, graph: &mut Graph, index: usize, spec: &NodeSpec) -> NodeId {
    let at = Point::default();
    let id = match &spec.kind {
        SpecKind::Supply(item) => {
            let item = ctx.item(item);
            graph.create_supplier_node(&ctx.data, item, at)
        }
        SpecKind::Consumer(item) => {
            let item = ctx.item(item);
            graph.create_consumer_node(&ctx.data, item, at)
        }
        SpecKind::Passthrough(item) => {
            let item = ctx.item(item);
            graph.create_passthrough_node(&ctx.data, item, at)
        }
        SpecKind::Recipe {
            name,
            inputs,
            outputs,
            efficiency,
        } => {
            let name = name.clone().unwrap_or_else(|| format!("recipe-{index}"));
            let recipe = ctx.recipe(&name);
            for (item, amount) in inputs {
                let item = ctx.item(item).item;
                ctx.data
                    .recipe_add_ingredient(recipe, item, f64::from(*amount), f64::NAN, f64::NAN);
            }
            for (item, amount) in outputs {
                let item = ctx.item(item).item;
                // The productive part must be non-zero for the bonus to change the ratios.
                let productive = if *efficiency > 0.0 { f64::from(*amount) } else { 0.0 };
                ctx.data
                    .recipe_add_product(recipe, item, f64::from(*amount), productive, f64::NAN);
            }
            // Built graphs are meant to be clean: no "unavailable assembler" warning.
            let assembler = ctx.assembler(super::TEST_ASSEMBLER);
            ctx.data[assembler].available_override = true;
            let id = ctx.recipe_node(graph, recipe, at);
            graph
                .edit_recipe(&ctx.data, id, |node| node.set_extra_productivity_bonus(*efficiency))
                .expect("recipe node");
            id
        }
    };
    if spec.target > 0.0 {
        graph.set_rate_type(&ctx.data, id, RateType::Manual);
        graph.set_desired_set_value(&ctx.data, id, f64::from(spec.target));
    }
    id
}

/// A built graph with the queries solver tests make.
pub struct BuiltData {
    pub graph: Graph,
    pub ctx: TestContext,
    nodes: Vec<NodeId>,
}

impl BuiltData {
    pub fn node(&self, handle: Handle) -> NodeId {
        self.nodes[handle.0]
    }

    /// Total actual rate of the supplier nodes of an item.
    pub fn supply_rate(&mut self, item: &str) -> f32 {
        let item = self.ctx.item(item);
        let suppliers = self
            .graph
            .suppliers(item)
            .filter(|n| matches!(n.kind(), NodeKind::Supplier(_)));
        suppliers.map(|n| self.graph.actual_rate(n.id())).sum::<f64>() as f32
    }

    /// Total actual rate of the consumer nodes of an item.
    pub fn consumed_rate(&mut self, item: &str) -> f32 {
        let item = self.ctx.item(item);
        let consumers = self
            .graph
            .consumers(item)
            .filter(|n| matches!(n.kind(), NodeKind::Consumer(_)));
        consumers.map(|n| self.graph.actual_rate(n.id())).sum::<f64>() as f32
    }

    fn recipe_nodes<'a>(&'a self, recipe: &'a str) -> impl Iterator<Item = NodeId> + 'a {
        let nodes = self.graph.nodes().filter(move |n| match n.kind() {
            NodeKind::Recipe(node) => self.ctx.data[node.recipe().recipe].name() == recipe,
            _ => false,
        });
        nodes.map(|n| n.id())
    }

    /// Total actual rate of the nodes of a recipe.
    pub fn recipe_rate(&self, recipe: &str) -> f32 {
        self.recipe_nodes(recipe)
            .map(|id| self.graph.actual_rate(id))
            .sum::<f64>() as f32
    }

    /// Incoming link throughput of an item at the first node of a recipe, from one supplier
    /// node if given.
    pub fn recipe_input_rate(&self, recipe: &str, item: &str, supplier: Option<NodeId>) -> f64 {
        let node = self.recipe_nodes(recipe).next().expect("no node of that recipe");
        self.graph[node]
            .input_links()
            .iter()
            .map(|&l| &self.graph[l])
            .filter(|l| self.ctx.data[l.item().item].name() == item)
            .filter(|l| supplier.is_none_or(|s| l.supplier() == s))
            .map(|l| self.graph.link_throughput(l.id()))
            .sum()
    }
}

/// Ore supplier -> recipe `chain` (ore to plate) -> plate consumer wanting 10
/// (`GraphSessionTestHelper.BuildSimpleChain`).
pub fn simple_chain() -> (GraphBuilder, [Handle; 3]) {
    let mut builder = GraphBuilder::new();
    let ore = builder.add(NodeSpec::supply("Ore"));
    let recipe = builder.add(NodeSpec::recipe(Some("chain")).input("Ore", 1.0).output("Plate", 1.0));
    let plate = builder.add(NodeSpec::consumer("Plate").target(10.0));
    builder.link(&[ore, recipe, plate]);
    (builder, [ore, recipe, plate])
}
