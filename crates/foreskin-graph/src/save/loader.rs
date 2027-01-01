//! Builds graph nodes from a document against a cache (`GraphSaveLoader.cs`, and
//! `ProductionGraphViewer.ApplySaveUi` / `ImportNodesFromDocument`).

use std::collections::HashMap;

use foreskin_data::enabled::{SavedEnabled, restore_saved_enabled};
use foreskin_data::model::{DataCache, ImportError, ItemId, PlantProcessId, QualityId, RecipeId};

use super::document::*;
use crate::graph::{Graph, GraphError, RateUnit};
use crate::links::{LinkId, LinkType, is_possible_connection};
use crate::nodes::{CarrierOverride, NodeId, Point, RateType};
use crate::quality::{AssemblerQualityPair, BeaconQualityPair, ItemQualityPair, ModuleQualityPair, RecipeQualityPair};
use crate::selectors::{AssemblerStyle, ModuleStyle};

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error(transparent)]
    Import(#[from] ImportError),
    #[error(transparent)]
    Graph(#[from] GraphError),
    /// An object a node or link names that the save does not list as included.
    #[error("the save uses \"{0}\" without including it")]
    NotIncluded(String),
}

/// What a load added to the graph.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Batch {
    pub nodes: Vec<NodeId>,
    pub links: Vec<LinkId>,
    /// The id each created node has in the document, to its new one, so that what refers to
    /// nodes from outside the graph can follow them.
    pub ids: HashMap<i32, NodeId>,
}

impl Batch {
    /// How far to move the new nodes to center them on `origin` (before grid alignment).
    pub fn import_offset(&self, graph: &Graph, origin: Point) -> Point {
        if self.nodes.is_empty() {
            return Point::default();
        }
        let count = self.nodes.len() as i64;
        let average = |axis: fn(Point) -> i32| {
            let sum: i64 = self.nodes.iter().map(|&n| i64::from(axis(graph[n].location))).sum();
            (sum / count) as i32
        };
        Point::new(
            origin.x.wrapping_sub(average(|p| p.x)),
            origin.y.wrapping_sub(average(|p| p.y)),
        )
    }

    pub fn move_by(&self, graph: &mut Graph, offset: Point) {
        for &id in &self.nodes {
            if let Some(node) = graph.node_mut(id) {
                node.location = Point::new(
                    node.location.x.wrapping_add(offset.x),
                    node.location.y.wrapping_add(offset.y),
                );
            }
        }
    }
}

/// Applies the view settings of a graph file that concern the graph and the cache; with
/// `set_enables` also what is enabled. Call it before [`load_graph`].
pub fn apply_viewer_settings(graph: &mut Graph, data: &mut DataCache, ui: &ViewerUi, set_enables: bool) {
    let unit = usize::try_from(ui.unit).ok().and_then(|i| RateUnit::ALL.get(i));
    graph.rate_unit = unit.copied().unwrap_or_default();
    graph.assembler_style = AssemblerStyle::from_option(ui.assembler_selector_style).unwrap_or_default();
    graph.module_style = ModuleStyle::from_option(ui.module_selector_style).unwrap_or_default();
    graph.enable_extra_productivity_for_non_miners = ui.extra_prod_for_non_miners;

    let fuels: Vec<ItemId> = ui
        .fuel_priority_list
        .iter()
        .filter_map(|name| data.items().get(name).copied())
        .collect();
    graph.fuel_selector.load_fuel_priority(&fuels);

    if set_enables {
        restore_saved_enabled(
            data,
            SavedEnabled {
                beacons: &ui.enabled_beacons,
                assemblers: &ui.enabled_assemblers,
                modules: &ui.enabled_modules,
                recipes: &ui.enabled_recipes,
            },
        );
    }
}

/// Saved names and ids resolved against the cache.
struct Links {
    qualities: HashMap<String, QualityId>,
    recipes: HashMap<i64, RecipeId>,
    plants: HashMap<i64, PlantProcessId>,
}

/// Adds "missing" objects to the cache for everything the document includes that it lacks.
fn import(data: &mut DataCache, document: &GraphDocument) -> Result<Links, ImportError> {
    data.process_imported_items(document.included_items.iter().map(String::as_str));
    let qualities = data.process_imported_qualities(
        document
            .included_qualities
            .iter()
            .map(|(name, level)| (name.as_str(), *level)),
    );
    data.process_imported_assemblers(document.included_assemblers.iter().map(String::as_str));
    data.process_imported_modules(document.included_modules.iter().map(String::as_str));
    data.process_imported_beacons(document.included_beacons.iter().map(String::as_str));
    Ok(Links {
        qualities,
        recipes: data.process_imported_recipes(&document.included_recipes)?,
        plants: data.process_imported_plant_processes(&document.included_plant_processes)?,
    })
}

/// Adds the nodes and links of `document` to `graph`, under new node ids. A node whose
/// quality, recipe or plant process the document does not include is skipped, as is a link
/// that is not possible. On an error the nodes added so far are removed again.
pub fn load_graph(
    graph: &mut Graph,
    data: &mut DataCache,
    document: &GraphDocument,
    apply_solver_settings: bool,
) -> Result<Batch, LoadError> {
    let links = import(data, document)?;
    if let (true, Some(solver)) = (apply_solver_settings, &document.solver) {
        graph.enable_extra_productivity_for_non_miners = solver.enable_extra_productivity_for_non_miners;
        graph.default_node_direction = solver.default_node_direction;
        graph.pull_output_nodes = solver.pull_output_nodes;
        graph.pull_output_nodes_power = solver.pull_output_nodes_power;
        graph.low_priority_power = solver.low_priority_power;
        graph.max_quality_steps = solver.max_quality_steps;
        if let Some(&quality) = links.qualities.get(&solver.default_quality) {
            graph.default_assembler_quality = Some(quality);
        }
    }

    let mut batch = Batch::default();
    let result = Loader {
        graph: &mut *graph,
        data,
        links,
        batch: &mut batch,
    }
    .run(document);
    match result {
        Ok(()) => Ok(batch),
        Err(error) => {
            for id in batch.nodes {
                // Only nodes that were just added.
                let _ = graph.delete_node(data, id);
            }
            Err(error)
        }
    }
}

struct Loader<'a> {
    graph: &'a mut Graph,
    data: &'a DataCache,
    links: Links,
    batch: &'a mut Batch,
}

impl Loader<'_> {
    fn run(&mut self, document: &GraphDocument) -> Result<(), LoadError> {
        for node in &document.nodes {
            if let Some(id) = self.node(node)? {
                self.batch.ids.insert(node.node_id, id);
            }
        }
        for link in &document.links {
            let ids = &self.batch.ids;
            let (Some(&supplier), Some(&consumer)) = (ids.get(&link.supplier_id), ids.get(&link.consumer_id)) else {
                continue;
            };
            let Some(&quality) = self.links.qualities.get(&link.quality) else {
                continue;
            };
            let item = ItemQualityPair::new(self.item(&link.item)?, quality);
            if is_possible_connection(self.data, self.graph, item, supplier, consumer) {
                let id = self.graph.create_link(self.data, supplier, consumer, item)?;
                self.batch.links.push(id);
            }
        }
        Ok(())
    }

    fn find_item(&self, name: &str) -> Option<ItemId> {
        let data = self.data;
        data.items()
            .get(name)
            .or_else(|| data.missing_items().get(name))
            .copied()
    }

    fn item(&self, name: &str) -> Result<ItemId, LoadError> {
        self.find_item(name)
            .ok_or_else(|| LoadError::NotIncluded(name.to_string()))
    }

    fn node(&mut self, node: &NodeDocument) -> Result<Option<NodeId>, LoadError> {
        let data = self.data;
        let at = node.location;
        let id = match &node.data {
            NodeData::Supplier { item, quality, .. }
            | NodeData::Consumer { item, quality, .. }
            | NodeData::Passthrough { item, quality, .. } => {
                let Some(&quality) = self.links.qualities.get(quality) else {
                    return Ok(None);
                };
                let item = ItemQualityPair::new(self.item(item)?, quality);
                match &node.data {
                    NodeData::Supplier { .. } => self.graph.create_supplier_node(data, item, at),
                    NodeData::Consumer { .. } => self.graph.create_consumer_node(data, item, at),
                    _ => self.graph.create_passthrough_node(data, item, at),
                }
            }
            NodeData::Spoil { input, output, quality } => {
                let Some(&quality) = self.links.qualities.get(quality) else {
                    return Ok(None);
                };
                let input = ItemQualityPair::new(self.item(input)?, quality);
                let output = self.item(output)?;
                self.graph.create_spoil_node(data, input, output, at)
            }
            NodeData::Plant { process_id, quality } => {
                let (Some(&quality), Some(&process)) =
                    (self.links.qualities.get(quality), self.links.plants.get(process_id))
                else {
                    return Ok(None);
                };
                self.graph.create_plant_node(data, process, quality, at)?
            }
            NodeData::Recipe(recipe) => match self.recipe_node(recipe, at)? {
                Some(id) => id,
                None => return Ok(None),
            },
        };
        // Recorded before anything else can fail, so that a failed load removes it.
        if !self.batch.nodes.contains(&id) {
            self.batch.nodes.push(id);
        }

        self.graph.set_rate_type(data, id, node.rate_type);
        if node.rate_type == RateType::Manual {
            let rate = match &node.data {
                NodeData::Supplier {
                    desired_rate_per_sec, ..
                }
                | NodeData::Passthrough {
                    desired_rate_per_sec, ..
                } => *desired_rate_per_sec,
                _ => None,
            };
            let value = node.desired_set_value.or(rate).unwrap_or(0.0);
            self.graph.set_desired_set_value(data, id, value);
        }
        let overrides = self.carrier_overrides(node);
        if let Some(created) = self.graph.node_mut(id) {
            created.direction = node.direction;
            created.set_completed(node.completed);
            created.set_carrier_overrides(overrides);
            if let Some(title) = &node.key_node_title {
                created.set_key_node(true);
                created.set_key_node_title(title.as_str());
            }
            if let NodeData::Passthrough { simple_draw, .. } = node.data {
                created.set_simple_draw(simple_draw);
            }
        }
        Ok(Some(id))
    }

    /// Those of tabs whose item and quality the cache knows; the carrier names stay as saved.
    fn carrier_overrides(&self, node: &NodeDocument) -> Vec<CarrierOverride> {
        node.carrier_overrides
            .iter()
            .filter_map(|c| {
                let item = self.find_item(&c.item)?;
                let &quality = self.links.qualities.get(&c.quality)?;
                Some(CarrierOverride {
                    side: if c.output { LinkType::Output } else { LinkType::Input },
                    item: ItemQualityPair::new(item, quality),
                    belt: c.belt.clone(),
                    inserter: c.inserter.clone(),
                })
            })
            .collect()
    }

    fn module(&self, module: &ModuleRef) -> Option<ModuleQualityPair> {
        let data = self.data;
        let &quality = self.links.qualities.get(&module.quality)?;
        let &module = data
            .modules()
            .get(&module.name)
            .or_else(|| data.missing_modules().get(&module.name))?;
        Some(ModuleQualityPair::new(module, quality))
    }

    fn recipe_node(&mut self, saved: &RecipeData, at: Point) -> Result<Option<NodeId>, LoadError> {
        let data = self.data;
        let (Some(&quality), Some(&recipe)) = (
            self.links.qualities.get(&saved.recipe_quality),
            self.links.recipes.get(&saved.recipe_id),
        ) else {
            return Ok(None);
        };

        // C# fails the load on a node left without assembler.
        let assembler = data
            .assemblers()
            .get(&saved.assembler)
            .or_else(|| data.missing_assemblers().get(&saved.assembler))
            .zip(self.links.qualities.get(&saved.assembler_quality))
            .map(|(&assembler, &quality)| AssemblerQualityPair::new(assembler, quality))
            .ok_or_else(|| LoadError::NotIncluded(saved.assembler.clone()))?;

        let assembler_modules: Vec<_> = saved.assembler_modules.iter().filter_map(|m| self.module(m)).collect();
        let fuel = saved.fuel.as_deref().map(|name| self.find_item(name));
        let burnt = saved.burnt.as_deref().map(|name| self.find_item(name));
        let beacon_quality = saved.beacon_quality.as_ref().and_then(|q| self.links.qualities.get(q));
        let beacon = match (&saved.beacon, beacon_quality) {
            (Some(name), Some(&quality)) => {
                let &beacon = data
                    .beacons()
                    .get(name)
                    .or_else(|| data.missing_beacons().get(name))
                    .ok_or_else(|| LoadError::NotIncluded(name.clone()))?;
                Some(BeaconQualityPair::new(beacon, quality))
            }
            _ => None,
        };
        let beacon_modules: Vec<_> = saved.beacon_modules.iter().filter_map(|m| self.module(m)).collect();

        let recipe = RecipeQualityPair::new(recipe, quality);
        let id = self.graph.create_recipe_node_with(data, recipe, assembler, at);
        self.batch.nodes.push(id);

        let mut fuels = std::mem::take(&mut self.graph.fuel_selector);
        let result = self.graph.edit_recipe(data, id, |node| {
            node.set_low_priority(saved.low_priority);
            node.set_neighbour_count(saved.neighbour_count);
            node.set_extra_productivity_bonus(saved.extra_productivity_bonus);
            node.change_assembler(data, assembler, &mut fuels);
            node.assembler_modules_mut().extend(assembler_modules);

            match fuel {
                Some(Some(fuel)) => node.change_fuel(data, Some(fuel), &mut fuels),
                Some(None) => {}
                None if data[assembler.assembler].is_burner() => node.change_fuel(data, None, &mut fuels),
                None => {}
            }
            match burnt {
                Some(burnt) => {
                    if node.fuel_remains(data) != burnt {
                        node.set_burnt_override(data, burnt);
                    }
                }
                None if node.fuel().is_some_and(|f| data[f].burn_result.is_some()) => {
                    node.set_burnt_override(data, None);
                }
                None => {}
            }

            if beacon.is_some() {
                node.choose_beacon(data, beacon);
                node.beacon_modules_mut().extend(beacon_modules);
                node.set_beacon_count(saved.beacon_count);
                node.set_beacons_per_assembler(saved.beacons_per_assembler);
                node.set_beacons_const(saved.beacons_const);
            }
        });
        self.graph.fuel_selector = fuels;
        result?;
        Ok(Some(id))
    }
}
