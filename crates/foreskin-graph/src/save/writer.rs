//! Documents from a live graph (`GraphSaveWriter.cs`, `GraphIncludedSetCollector.cs`).

use std::collections::BTreeSet;

use foreskin_data::model::{
    DataCache, DataObject, ItemId, NameMap, PlantProcessId, PlantShort, QualityId, RecipeId, RecipeShort,
};

use super::document::*;
use super::{Annotation, SAVE_VERSION};
use crate::graph::Graph;
use crate::links::LinkType;
use crate::nodes::{Node, NodeKind, Point, RateType, RecipeNode};
use crate::quality::ModuleQualityPair;

/// The parts of a graph file that belong to the view.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewState {
    pub view_offset: Point,
    pub view_scale: f32,
    pub annotations: Vec<Annotation>,
    pub annotation_dpi: i32,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            view_offset: Point::default(),
            view_scale: 1.0,
            annotations: Vec::new(),
            annotation_dpi: 96,
        }
    }
}

/// What the saved nodes refer to.
#[derive(Default)]
struct Included {
    items: BTreeSet<String>,
    assemblers: BTreeSet<String>,
    modules: BTreeSet<String>,
    beacons: BTreeSet<String>,
    qualities: BTreeSet<(String, i32)>,
    /// In order of first use.
    recipes: Vec<RecipeId>,
    plants: Vec<PlantProcessId>,
}

impl Included {
    fn quality(&mut self, data: &DataCache, quality: QualityId) {
        let quality = &data[quality];
        self.qualities.insert((quality.name().to_string(), quality.level));
    }

    fn node(&mut self, data: &DataCache, node: &Node) {
        match node.kind() {
            NodeKind::Recipe(recipe) => self.recipe_node(data, recipe),
            NodeKind::Plant(plant) => {
                if !self.plants.contains(&plant.plant_process()) {
                    self.plants.push(plant.plant_process());
                }
                self.quality(data, plant.seed().quality);
            }
            NodeKind::Supplier(node) | NodeKind::Consumer(node) => self.quality(data, node.item().quality),
            NodeKind::Passthrough(node) => self.quality(data, node.item().quality),
            NodeKind::Spoil(node) => self.quality(data, node.input().quality),
        }
        let used = node.inputs().iter().chain(node.outputs());
        self.items.extend(used.map(|pair| data[pair.item].name().to_string()));
    }

    fn recipe_node(&mut self, data: &DataCache, node: &RecipeNode) {
        let recipe = node.recipe();
        if !self.recipes.contains(&recipe.recipe) {
            self.recipes.push(recipe.recipe);
        }
        let assembler = node.selected_assembler();
        self.assemblers.insert(data[assembler.assembler].name().to_string());
        if let Some(beacon) = node.beacon() {
            self.beacons.insert(data[beacon.beacon].name().to_string());
        }
        self.quality(data, recipe.quality);
        self.quality(data, assembler.quality);
        // The beacon's quality is not listed: C# includes the recipe's again.
        for module in node.assembler_modules().iter().chain(node.beacon_modules()) {
            self.modules.insert(data[module.module].name().to_string());
            self.quality(data, module.quality);
        }
    }

    /// Loaded recipes first, then missing ones.
    fn recipe_shorts(&self, data: &DataCache) -> Vec<RecipeShort> {
        let (missing, loaded): (Vec<RecipeId>, Vec<RecipeId>) =
            self.recipes.iter().copied().partition(|&r| data[r].is_missing);
        loaded
            .into_iter()
            .chain(missing)
            .map(|r| RecipeShort::from_recipe(data, r))
            .collect()
    }

    fn plant_shorts(&self, data: &DataCache) -> Vec<PlantShort> {
        let (missing, loaded): (Vec<PlantProcessId>, Vec<PlantProcessId>) =
            self.plants.iter().copied().partition(|&p| data[p].is_missing);
        loaded
            .into_iter()
            .chain(missing)
            .map(|p| PlantShort::from_process(data, p))
            .collect()
    }
}

fn module_refs(data: &DataCache, modules: &[ModuleQualityPair]) -> Vec<ModuleRef> {
    modules
        .iter()
        .map(|m| ModuleRef {
            name: data[m.module].name().to_string(),
            quality: data[m.quality].name().to_string(),
        })
        .collect()
}

/// The graph, or the part of it chosen by [`Graph::serialize_node_ids`].
pub fn build_graph(graph: &Graph, data: &DataCache) -> GraphDocument {
    let (nodes, links) = graph.fragment();
    let mut included = Included::default();
    if let Some(quality) = graph.default_assembler_quality {
        included.quality(data, quality);
    }
    for node in &nodes {
        included.node(data, node);
    }

    GraphDocument {
        version: SAVE_VERSION,
        included_recipes: included.recipe_shorts(data),
        included_plant_processes: included.plant_shorts(data),
        included_items: included.items.into_iter().collect(),
        included_qualities: included.qualities.into_iter().collect(),
        included_assemblers: included.assemblers.into_iter().collect(),
        included_modules: included.modules.into_iter().collect(),
        included_beacons: included.beacons.into_iter().collect(),
        solver: Some(SolverSettings {
            enable_extra_productivity_for_non_miners: graph.enable_extra_productivity_for_non_miners,
            default_node_direction: graph.default_node_direction,
            pull_output_nodes: graph.pull_output_nodes,
            pull_output_nodes_power: graph.pull_output_nodes_power,
            low_priority_power: graph.low_priority_power,
            max_quality_steps: graph.max_quality_steps,
            default_quality: graph
                .default_assembler_quality
                .map_or_else(|| "normal".to_string(), |q| data[q].name().to_string()),
        }),
        nodes: nodes.iter().map(|node| node_document(graph, data, node)).collect(),
        links: links
            .iter()
            .map(|link| LinkDocument {
                supplier_id: link.supplier().0,
                consumer_id: link.consumer().0,
                item: data[link.item().item].name().to_string(),
                quality: data[link.item().quality].name().to_string(),
            })
            .collect(),
    }
}

fn node_document(graph: &Graph, data: &DataCache, node: &Node) -> NodeDocument {
    let item = |id: ItemId| data[id].name().to_string();
    let quality = |id: QualityId| data[id].name().to_string();
    let manual = node.rate_type() == RateType::Manual;
    let rate = manual.then(|| node.desired_rate_per_sec());
    let kind = match node.kind() {
        NodeKind::Supplier(supplier) => NodeData::Supplier {
            item: item(supplier.item().item),
            quality: quality(supplier.item().quality),
            desired_rate_per_sec: rate,
        },
        NodeKind::Consumer(consumer) => NodeData::Consumer {
            item: item(consumer.item().item),
            quality: quality(consumer.item().quality),
            desired_rate_per_sec: rate,
        },
        NodeKind::Passthrough(passthrough) => NodeData::Passthrough {
            item: item(passthrough.item().item),
            quality: quality(passthrough.item().quality),
            desired_rate_per_sec: rate,
            simple_draw: passthrough.simple_draw(),
        },
        NodeKind::Recipe(recipe) => NodeData::Recipe(Box::new(recipe_data(data, recipe))),
        NodeKind::Spoil(spoil) => NodeData::Spoil {
            input: item(spoil.input().item),
            output: item(spoil.output().item),
            quality: quality(spoil.input().quality),
        },
        NodeKind::Plant(plant) => NodeData::Plant {
            process_id: data[plant.plant_process()].plant_id,
            quality: quality(plant.seed().quality),
        },
    };
    NodeDocument {
        node_id: node.id().0,
        location: node.location,
        rate_type: node.rate_type(),
        desired_set_value: manual.then(|| graph.desired_set_value(data, node.id())),
        direction: node.direction,
        key_node_title: node.is_key_node().then(|| node.key_node_title().to_string()),
        completed: node.is_completed(),
        carrier_overrides: carrier_documents(data, node),
        data: kind,
    }
}

/// The overrides of tabs the node still has.
fn carrier_documents(data: &DataCache, node: &Node) -> Vec<CarrierDocument> {
    node.carrier_overrides()
        .iter()
        .filter(|o| {
            let tabs = match o.side {
                LinkType::Input => node.inputs(),
                LinkType::Output => node.outputs(),
            };
            tabs.contains(&o.item)
        })
        .map(|o| CarrierDocument {
            output: o.side == LinkType::Output,
            item: data[o.item.item].name().to_string(),
            quality: data[o.item.quality].name().to_string(),
            belt: o.belt.clone(),
            inserter: o.inserter.clone(),
        })
        .collect()
}

fn recipe_data(data: &DataCache, node: &RecipeNode) -> RecipeData {
    let recipe = node.recipe();
    let assembler = node.selected_assembler();
    let beacon = node.beacon();
    let has_beacon = beacon.is_some();
    let item = |id: ItemId| data[id].name().to_string();
    RecipeData {
        recipe_id: data[recipe.recipe].recipe_id,
        recipe_quality: data[recipe.quality].name().to_string(),
        neighbour_count: node.neighbour_count(),
        extra_productivity_bonus: node.extra_productivity_bonus(),
        low_priority: node.low_priority(),
        assembler: data[assembler.assembler].name().to_string(),
        assembler_quality: data[assembler.quality].name().to_string(),
        assembler_modules: module_refs(data, node.assembler_modules()),
        fuel: node.fuel().map(item),
        burnt: node.fuel_remains(data).map(item),
        beacon: beacon.map(|b| data[b.beacon].name().to_string()),
        beacon_quality: beacon.map(|b| data[b.quality].name().to_string()),
        beacon_modules: if has_beacon {
            module_refs(data, node.beacon_modules())
        } else {
            Vec::new()
        },
        beacon_count: if has_beacon { node.beacon_count() } else { 0.0 },
        beacons_per_assembler: if has_beacon { node.beacons_per_assembler() } else { 0.0 },
        beacons_const: if has_beacon { node.beacons_const() } else { 0.0 },
    }
}

/// The names of the enabled objects, sorted.
fn enabled_names<V: Copy>(map: &NameMap<V>, enabled: impl Fn(V) -> bool) -> Vec<String> {
    let names: BTreeSet<&str> = map
        .iter()
        .filter(|&(_, &id)| enabled(id))
        .map(|(name, _)| name)
        .collect();
    names.into_iter().map(str::to_string).collect()
}

/// A whole graph file.
pub fn build_viewer(graph: &Graph, data: &DataCache, view: ViewState) -> ViewerDocument {
    ViewerDocument {
        version: SAVE_VERSION,
        saved_preset_name: data.preset_name.clone(),
        included_mods: data
            .included_mods()
            .iter()
            .map(|(name, version)| (name.to_string(), version.clone()))
            .collect(),
        graph: build_graph(graph, data),
        ui: Some(ViewerUi {
            unit: graph.rate_unit as i32,
            view_offset: view.view_offset,
            view_scale: view.view_scale,
            extra_prod_for_non_miners: graph.enable_extra_productivity_for_non_miners,
            assembler_selector_style: graph.assembler_style.option(),
            module_selector_style: graph.module_style.option(),
            fuel_priority_list: graph
                .fuel_selector
                .fuel_priority()
                .iter()
                .map(|&fuel| data[fuel].name().to_string())
                .collect(),
            enabled_recipes: enabled_names(data.recipes(), |id| data[id].enabled()),
            enabled_assemblers: enabled_names(data.assemblers(), |id| data[id].enabled()),
            enabled_modules: enabled_names(data.modules(), |id| data[id].enabled()),
            enabled_beacons: enabled_names(data.beacons(), |id| data[id].enabled()),
            old_import: false,
        }),
        annotations: view.annotations,
        annotation_dpi: view.annotation_dpi,
    }
}
