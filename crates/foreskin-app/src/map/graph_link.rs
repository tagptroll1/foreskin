//! Blocks of the plan and recipe nodes of the graph, tied both ways. `foreskin-map` knows a
//! node only as a number, so everything that needs the preset or the graph is here: what a
//! recipe makes, how fast a block makes it, a node made from a block, a block placed from a
//! node.

use foreskin_data::model::{DataCache, ItemId};
use foreskin_graph::nodes::{NodeId, NodeKind, Point, RateType};
use foreskin_graph::quality::{AssemblerQualityPair, ItemQualityPair, RecipeQualityPair};
use foreskin_graph::session::Session;
use foreskin_map::plan::{Block, Flow, Plan, PortKind, RecipeIo};

use super::GraphInfo;

/// Machines count as whole after this much less than an integer, so a node of 6.000001
/// machines is six.
const ROUNDING: f64 = 1e-6;

fn flow_of(data: &DataCache, item: ItemId) -> Flow {
    let item = &data[item];
    Flow {
        name: item.base.name().to_string(),
        fluid: item.is_fluid(),
    }
}

/// What a recipe takes and makes, in the recipe's order; `None` for a recipe the preset lacks.
pub fn recipe_io(data: &DataCache, recipe: &str) -> Option<RecipeIo> {
    let recipe = &data[*data.recipes().get(recipe)?];
    Some(RecipeIo {
        inputs: recipe.ingredients.iter().map(|i| flow_of(data, i.item)).collect(),
        outputs: recipe.products.iter().map(|p| flow_of(data, p.item)).collect(),
    })
}

/// What one machine takes and makes per second, in the order of a block's ports (inputs, then
/// outputs), without modules or beacons. `None` for a recipe or machine the preset lacks.
pub fn machine_rates(data: &DataCache, machine: &str, recipe: &str) -> Option<Vec<f64>> {
    let recipe = &data[*data.recipes().get(recipe)?];
    let machine = &data[*data.assemblers().get(machine)?];
    let crafts = machine.speed(data.default_quality()) / recipe.time;
    let inputs = recipe.ingredients.iter().map(|ingredient| ingredient.amount * crafts);
    let outputs = recipe.products.iter().map(|product| product.amount * crafts);
    Some(inputs.chain(outputs).collect())
}

/// The rate of every port of an unlinked block: one machine's, times the members.
pub fn block_rates(data: &DataCache, block: &Block) -> Vec<f64> {
    let (Some(machine), Some(recipe)) = (&block.machine, &block.recipe) else {
        return vec![0.0; block.ports.len()];
    };
    let mut rates = machine_rates(data, machine, recipe).unwrap_or_default();
    rates.resize(block.ports.len(), 0.0);
    rates.iter().map(|rate| rate * block.members.len() as f64).collect()
}

fn node_id(node: u32) -> Option<NodeId> {
    Some(NodeId(i32::try_from(node).ok()?))
}

/// How many machines the node needs at its solved rate; `None` if the node is gone.
pub fn node_machines(session: &Session, node: u32) -> Option<f64> {
    let id = node_id(node)?;
    session.graph().node(id)?;
    Some(session.graph().actual_set_value(session.data(), id))
}

/// Whole machines for a node's machine count.
pub fn whole_machines(machines: f64) -> u32 {
    (machines - ROUNDING).ceil().max(0.0) as u32
}

/// The rate of every port of a block linked to a node: the node's, so modules and beacons
/// count. A block whose node is gone falls back to [`block_rates`].
pub fn linked_rates(session: &Session, block: &Block) -> Vec<f64> {
    let data = session.data();
    let fallback = block_rates(data, block);
    let Some(number) = block.graph_node else {
        return fallback;
    };
    let Some(node) = node_id(number).and_then(|id| session.graph().node(id)) else {
        return fallback;
    };
    let NodeKind::Recipe(recipe) = node.kind() else {
        return fallback;
    };
    let per_second = node.actual_rate_per_sec();
    let quality = data.default_quality();
    let machines = node_machines(session, number).unwrap_or(0.0);
    let scale = machines / (block.members.len().max(1) as f64);
    block
        .ports
        .iter()
        .zip(fallback)
        .map(|(port, fallback)| {
            let item = data.items().get(port.flow.name.as_str()).copied();
            let pair = item.map(|item| ItemQualityPair::new(item, quality));
            let per_unit = pair.and_then(|pair| match port.kind {
                PortKind::Input => recipe.input_rate_for(pair),
                PortKind::Output => recipe.output_rate_for(pair),
            });
            // A node that was not solved yet still has its machines to go by.
            per_unit.map_or(fallback * scale, |per_unit| per_unit * per_second)
        })
        .collect()
}

/// The rate of every port of a block, whichever way it is made.
pub fn rates_of(session: &Session, block: &Block) -> Vec<f64> {
    match block.graph_node {
        Some(_) => linked_rates(session, block),
        None => block_rates(session.data(), block),
    }
}

/// A node made from a block: its recipe and machine, set so that it needs exactly as many
/// machines as the block has members. Returns the node's id.
pub fn create_node(session: &mut Session, block: &Block, location: Point) -> Result<u32, String> {
    let (Some(recipe), Some(machine)) = (&block.recipe, &block.machine) else {
        return Err("The block has no recipe".into());
    };
    let data = session.data();
    let quality = data.default_quality();
    let found = data.recipes().get(recipe.as_str());
    let recipe_id = *found.ok_or("The recipe is not in the preset")?;
    let entity = data.assemblers().get(machine.as_str()).copied();
    let id = session
        .create_recipe_node(RecipeQualityPair::new(recipe_id, quality), location)
        .map_err(|error| error.to_string())?;
    if let Some(entity) = entity {
        let pair = AssemblerQualityPair::new(entity, quality);
        session
            .edit_recipe(id, |_, node, _| node.set_assembler(pair))
            .map_err(|error| error.to_string())?;
    }
    session.set_rate_type(id, RateType::Manual);
    session.set_desired_set_value(id, block.members.len() as f64);
    u32::try_from(id.0).map_err(|_| "The node has no usable id".to_string())
}

/// What "Place on map" puts down for a recipe node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodePlacement {
    pub node: u32,
    pub machine: String,
    /// The user's name of the machine.
    pub machine_label: String,
    pub recipe: String,
    pub io: RecipeIo,
    /// The node's machines rounded up.
    pub count: u32,
}

/// The machine, recipe and count of a recipe node; `None` for another kind of node.
pub fn placement_of(session: &Session, node: u32) -> Option<NodePlacement> {
    let id = node_id(node)?;
    let graph_node = session.graph().node(id)?;
    let NodeKind::Recipe(recipe) = graph_node.kind() else {
        return None;
    };
    let data = session.data();
    let machine = &data[recipe.selected_assembler().assembler];
    let recipe_name = data[recipe.recipe().recipe].base.name().to_string();
    Some(NodePlacement {
        node,
        machine: machine.base.name().to_string(),
        machine_label: machine.base.friendly_name().to_string(),
        io: recipe_io(data, &recipe_name)?,
        recipe: recipe_name,
        count: whole_machines(node_machines(session, node)?).max(1),
    })
}

/// The nodes blocks are tied to that are no longer in the graph.
pub fn deleted_nodes(plan: &Plan, session: &Session) -> Vec<u32> {
    let blocks = plan.surfaces.values().flat_map(|surface| &surface.blocks);
    let tied = blocks.filter_map(|block| block.graph_node);
    tied.filter(|&node| node_machines(session, node).is_none()).collect()
}

/// Cuts the tie of every block whose node is no longer in the graph; how many were cut.
pub fn unlink_deleted(plan: &mut Plan, session: &Session) -> usize {
    let gone = deleted_nodes(plan, session);
    gone.into_iter().map(|node| plan.unlink_node(node)).sum()
}

/// What the map draws of the blocks: every port's rate and the notes of linked blocks whose
/// machine count is off.
pub fn graph_info(session: &Session, plan: &Plan) -> GraphInfo {
    let mut info = GraphInfo::default();
    for block in plan.surfaces.values().flat_map(|surface| &surface.blocks) {
        info.rates.insert(block.id, rates_of(session, block));
        if let Some(note) = mismatch(session, block) {
            info.mismatch.insert(block.id, note);
        }
    }
    info
}

/// "needs 6, placed 5" for a linked block whose count is off; `None` while they agree.
pub fn mismatch(session: &Session, block: &Block) -> Option<String> {
    let needed = whole_machines(node_machines(session, block.graph_node?)?);
    let placed = u32::try_from(block.members.len()).unwrap_or(u32::MAX);
    (needed != placed).then(|| format!("needs {needed}, placed {placed}"))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use foreskin_data::load::{LoadOptions, Preset, load_preset};
    use foreskin_graph::graph::Graph;
    use foreskin_graph::save::{ViewerDocument, read_viewer};
    use foreskin_map::plan::{BlockId, GridSpec, Site};

    use super::*;
    use crate::document::Document;
    use crate::settings::store::Settings;

    fn vanilla() -> DataCache {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/presets");
        let options = LoadOptions {
            load_icons: false,
            filter_recipes: true,
        };
        load_preset(&Preset::new("Factorio 2.0 Vanilla", dir), options, |_, _| {}).unwrap()
    }

    fn session() -> Session {
        let data = vanilla();
        let mut graph = Graph::new();
        graph.default_assembler_quality = Some(data.default_quality());
        Session::new(graph, Arc::new(data))
    }

    /// Six stone furnaces smelting iron plates, grouped.
    fn furnaces(session: &Session) -> (Plan, Block) {
        let mut plan = Plan::default();
        let site = Site {
            surface: "nauvis",
            map: None,
        };
        let io = recipe_io(session.data(), "iron-plate").unwrap();
        let machine = foreskin_map::plan::NewEntity {
            name: "stone-furnace".into(),
            size: (2, 2),
            position: foreskin_map::geometry::TilePosition::new(0, 0),
            direction: foreskin_map::plan::PlanDirection::North,
            recipe: Some("iron-plate".into()),
            settings: None,
        };
        let spec = GridSpec { columns: 3, gap: false };
        let placed = plan.place_block(site, &machine, 6, spec, "Stone furnace", &io);
        let id = placed.unwrap();
        let block = plan.block("nauvis", id).unwrap().clone();
        (plan, block)
    }

    #[test]
    fn six_stone_furnaces_make_1_875_iron_plates_a_second() {
        let session = session();
        let (_, block) = furnaces(&session);
        assert_eq!(block.members.len(), 6);
        let names: Vec<_> = block.ports.iter().map(|p| p.flow.name.as_str()).collect();
        assert_eq!(names, ["iron-ore", "iron-plate"]);
        // 3.2 s per craft at speed 1: 0.3125 plates a second each.
        let rates = block_rates(session.data(), &block);
        assert!((rates[0] - 1.875).abs() < 1e-9, "{rates:?}");
        assert!((rates[1] - 1.875).abs() < 1e-9, "{rates:?}");
    }

    #[test]
    fn a_node_made_from_a_block_has_as_many_buildings_as_members() {
        let mut session = session();
        let (mut plan, block) = furnaces(&session);
        let node = create_node(&mut session, &block, Point::new(0, 0)).unwrap();
        let machines = node_machines(&session, node).unwrap();
        assert!((machines - 6.0).abs() < 1e-6, "{machines}");

        let id = block.id;
        plan.set_graph_node("nauvis", id, Some(node)).unwrap();
        let linked = plan.block("nauvis", id).unwrap().clone();
        assert_eq!(mismatch(&session, &linked), None);
        let rates = linked_rates(&session, &linked);
        assert!((rates[1] - 1.875).abs() < 1e-6, "{rates:?}");

        // More machines wanted: the label says so.
        session.set_desired_set_value(NodeId(i32::try_from(node).unwrap()), 7.0);
        assert_eq!(mismatch(&session, &linked), Some("needs 7, placed 6".into()));

        // The node is deleted: the block stays, untied.
        session.delete_node(NodeId(i32::try_from(node).unwrap()));
        assert_eq!(unlink_deleted(&mut plan, &session), 1);
        let after = plan.block("nauvis", id).unwrap();
        assert_eq!((after.graph_node, after.members.len()), (None, 6));
    }

    fn recipe_node(session: &mut Session, recipe: &str) -> NodeId {
        let recipe = session.data().recipes().get(recipe).copied().unwrap();
        let pair = RecipeQualityPair::new(recipe, session.data().default_quality());
        session.create_recipe_node(pair, Point::new(0, 0)).unwrap()
    }

    /// A block tied to an iron plate node, which comes after a node that is then deleted and
    /// before a copper plate node: loading moves the numbers, and the old one names copper.
    fn tied_after_a_deleted_node() -> (Document, BlockId) {
        let mut document = Document::new(vanilla(), &Settings::default(), false);
        let session = document.session_mut();
        let first = recipe_node(session, "iron-gear-wheel");
        let (mut plan, block) = furnaces(session);
        let node = create_node(session, &block, Point::new(0, 0)).unwrap();
        recipe_node(session, "copper-plate");
        session.delete_node(first);
        plan.set_graph_node("nauvis", block.id, Some(node)).unwrap();
        *document.plan_mut() = plan;
        assert_eq!(tie(&document, block.id), (1, "iron-plate".to_string()));
        (document, block.id)
    }

    /// The node a block is tied to and its recipe.
    fn tie(document: &Document, block: BlockId) -> (u32, String) {
        let node = document.plan().block("nauvis", block).unwrap().graph_node.unwrap();
        (node, placement_of(document.session(), node).unwrap().recipe)
    }

    /// Saves the document and opens the file again.
    fn reopen(mut document: Document) -> Document {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("graph.fjson");
        document.save(path.clone()).unwrap();
        let saved: ViewerDocument = read_viewer(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let opened = Document::open(vanilla(), &Settings::default(), false, path, &saved).unwrap();
        // While the file is still there.
        assert_eq!(opened.save_prompt(), None);
        assert!(!opened.dirty());
        opened
    }

    #[test]
    fn opening_keeps_a_block_tied_to_its_node() {
        let (document, block) = tied_after_a_deleted_node();
        let opened = reopen(document);
        assert_eq!(tie(&opened, block), (0, "iron-plate".to_string()));
    }

    #[test]
    fn reloading_keeps_a_block_tied_to_its_node() {
        let (old, block) = tied_after_a_deleted_node();
        let saved = old.viewer_document();
        let reloaded = Document::reload(vanilla(), &Settings::default(), false, &old, &saved).unwrap();
        assert_eq!(tie(&reloaded, block), (0, "iron-plate".to_string()));
    }

    #[test]
    fn opening_cuts_the_tie_to_a_node_that_is_not_in_the_graph() {
        let (mut document, block) = tied_after_a_deleted_node();
        document.plan_mut().set_graph_node("nauvis", block, Some(9)).unwrap();
        let opened = reopen(document);
        let block = opened.plan().block("nauvis", block).unwrap();
        assert_eq!((block.graph_node, block.members.len()), (None, 6));
    }

    #[test]
    fn a_node_of_5_2_machines_is_placed_as_6() {
        let mut session = session();
        let data = session.data();
        let quality = data.default_quality();
        let recipe = data.recipes().get("iron-plate").copied().unwrap();
        let furnace = data.assemblers().get("stone-furnace").copied().unwrap();
        let id = session
            .create_recipe_node(RecipeQualityPair::new(recipe, quality), Point::new(0, 0))
            .unwrap();
        let pair = AssemblerQualityPair::new(furnace, quality);
        session.edit_recipe(id, |_, node, _| node.set_assembler(pair)).unwrap();
        session.set_rate_type(id, RateType::Manual);
        session.set_desired_set_value(id, 5.2);

        let node = u32::try_from(id.0).unwrap();
        let placement = placement_of(&session, node).unwrap();
        assert_eq!((placement.count, placement.machine.as_str()), (6, "stone-furnace"));

        let mut plan = Plan::default();
        let site = Site {
            surface: "nauvis",
            map: None,
        };
        let machine = foreskin_map::plan::NewEntity {
            name: placement.machine.clone(),
            size: (2, 2),
            position: foreskin_map::geometry::TilePosition::new(0, 0),
            direction: foreskin_map::plan::PlanDirection::North,
            recipe: Some(placement.recipe.clone()),
            settings: None,
        };
        let columns = foreskin_map::plan::block::default_columns(placement.count);
        let spec = GridSpec { columns, gap: true };
        let label = &placement.machine_label;
        let placed = plan.place_block(site, &machine, placement.count, spec, label, &placement.io);
        let block = placed.unwrap();
        plan.set_graph_node("nauvis", block, Some(node)).unwrap();
        let block = plan.block("nauvis", block).unwrap();
        assert_eq!(block.members.len(), 6);
        assert_eq!(mismatch(&session, block), None);
    }
}
