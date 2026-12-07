//! The JSON shapes, with names and property order as on disk (`GraphSaveWireModels.cs`), and
//! their mapping to documents (`GraphSaveWireMapper.cs`).

use foreskin_data::model::{PlantShort, RecipeShort};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use super::document::*;
use super::node_wire::{
    ITEM_ERROR, ModuleWire, NodeWire, QUALITY_ERROR, direction_in, direction_out, format_point, modules_in,
    modules_out, parse_point,
};
use super::stj::{from_value, number, optional_number};
use super::{Annotation, GRAPH_OBJECT, NODE_COPY_OBJECT, SAVE_VERSION, VIEWER_OBJECT};

/// A JSON object of amounts by item name, in order.
#[derive(Debug, Clone, Default)]
struct Amounts(Vec<(String, f64)>);

impl Serialize for Amounts {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(name, amount)| (name, amount)))
    }
}

impl<'de> Deserialize<'de> for Amounts {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Map::<String, Value>::deserialize(deserializer)?
            .into_iter()
            .map(|(name, amount)| {
                from_value::<f64>(amount)
                    .map(|amount| (name, amount))
                    .map_err(D::Error::custom)
            })
            .collect::<Result<_, _>>()
            .map(Amounts)
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub(super) struct GraphWire {
    #[serde(deserialize_with = "number")]
    version: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    object: Option<String>,
    enable_extra_productivity_for_non_miners: bool,
    #[serde(deserialize_with = "number")]
    default_node_direction: i32,
    #[serde(rename = "Solver_PullOutputNodes")]
    pull_output_nodes: bool,
    #[serde(rename = "Solver_PullOutputNodesPower", deserialize_with = "number")]
    pull_output_nodes_power: f64,
    #[serde(rename = "Solver_LowPriorityPower", deserialize_with = "number")]
    low_priority_power: f64,
    #[serde(deserialize_with = "number")]
    max_quality_steps: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    default_quality: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    included_items: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    included_recipes: Option<Vec<RecipeShortWire>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    included_plant_processes: Option<Vec<PlantShortWire>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    included_assemblers: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    included_modules: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    included_beacons: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    included_qualities: Option<Vec<QualityWire>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    nodes: Option<Vec<NodeWire>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    node_links: Option<Vec<LinkWire>>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub(super) struct ViewerWire {
    #[serde(deserialize_with = "number")]
    version: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    object: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    saved_preset_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    included_mods: Option<Vec<String>>,
    #[serde(deserialize_with = "number")]
    unit: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    view_offset: Option<String>,
    #[serde(deserialize_with = "number")]
    view_scale: f32,
    extra_prod_for_non_miners: bool,
    #[serde(deserialize_with = "number")]
    assembler_selector_style: i32,
    #[serde(deserialize_with = "number")]
    module_selector_style: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    fuel_priority_list: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    enabled_recipes: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    enabled_assemblers: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    enabled_modules: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    enabled_beacons: Option<Vec<String>>,
    old_import: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    production_graph: Option<GraphWire>,
    #[serde(skip_serializing_if = "Option::is_none")]
    annotations: Option<Vec<Annotation>>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "optional_number")]
    annotation_dpi: Option<i32>,
}

impl Default for ViewerWire {
    fn default() -> Self {
        Self {
            version: 0,
            object: None,
            saved_preset_name: None,
            included_mods: None,
            unit: 0,
            view_offset: None,
            view_scale: 1.0,
            extra_prod_for_non_miners: false,
            assembler_selector_style: 0,
            module_selector_style: 0,
            fuel_priority_list: None,
            enabled_recipes: None,
            enabled_assemblers: None,
            enabled_modules: None,
            enabled_beacons: None,
            old_import: false,
            production_graph: None,
            annotations: None,
            annotation_dpi: None,
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub(super) struct NodeCopyWire {
    #[serde(deserialize_with = "number")]
    version: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    object: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    assembler: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    assembler_quality: Option<String>,
    #[serde(deserialize_with = "number")]
    neighbours: f64,
    #[serde(deserialize_with = "number")]
    extra_productivity: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    a_modules: Option<Vec<ModuleWire>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    b_modules: Option<Vec<ModuleWire>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fuel: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    beacon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    beacon_quality: Option<String>,
    #[serde(deserialize_with = "number")]
    beacon_count: f64,
    #[serde(rename = "BeaconsPA", deserialize_with = "number")]
    beacons_pa: f64,
    #[serde(deserialize_with = "number")]
    beacons_c: f64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub(super) struct KeyNodeWire {
    item1: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    item2: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct RecipeShortWire {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(rename = "RecipeID", deserialize_with = "number")]
    recipe_id: i64,
    #[serde(rename = "isMissing")]
    is_missing: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    ingredients: Option<Amounts>,
    #[serde(skip_serializing_if = "Option::is_none")]
    products: Option<Amounts>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct PlantShortWire {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(rename = "PlantID", deserialize_with = "number")]
    plant_id: i64,
    #[serde(rename = "isMissing")]
    is_missing: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    products: Option<Amounts>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct QualityWire {
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    #[serde(deserialize_with = "number")]
    value: i32,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct LinkWire {
    #[serde(rename = "SupplierID", deserialize_with = "number")]
    supplier_id: i32,
    #[serde(rename = "ConsumerID", deserialize_with = "number")]
    consumer_id: i32,
    #[serde(rename = "Item", skip_serializing_if = "Option::is_none")]
    item: Option<String>,
    #[serde(rename = "Quality", skip_serializing_if = "Option::is_none")]
    quality: Option<String>,
}

impl From<GraphWire> for GraphDocument {
    fn from(wire: GraphWire) -> Self {
        let amounts = |a: Option<Amounts>| a.unwrap_or_default().0;
        GraphDocument {
            version: wire.version,
            included_items: wire.included_items.unwrap_or_default(),
            included_qualities: wire
                .included_qualities
                .unwrap_or_default()
                .into_iter()
                .map(|q| (q.key.unwrap_or_default(), q.value))
                .collect(),
            included_recipes: wire
                .included_recipes
                .unwrap_or_default()
                .into_iter()
                .map(|r| RecipeShort {
                    name: r.name.unwrap_or_else(|| "<JSON ERROR>".to_string()),
                    recipe_id: r.recipe_id,
                    is_missing: r.is_missing,
                    ingredients: amounts(r.ingredients),
                    products: amounts(r.products),
                })
                .collect(),
            included_plant_processes: wire
                .included_plant_processes
                .unwrap_or_default()
                .into_iter()
                .map(|p| PlantShort {
                    name: p.name.unwrap_or_else(|| "JSON ERROR".to_string()),
                    plant_id: p.plant_id,
                    is_missing: p.is_missing,
                    products: amounts(p.products),
                })
                .collect(),
            included_assemblers: wire.included_assemblers.unwrap_or_default(),
            included_modules: wire.included_modules.unwrap_or_default(),
            included_beacons: wire.included_beacons.unwrap_or_default(),
            solver: Some(SolverSettings {
                enable_extra_productivity_for_non_miners: wire.enable_extra_productivity_for_non_miners,
                default_node_direction: direction_in(wire.default_node_direction),
                pull_output_nodes: wire.pull_output_nodes,
                pull_output_nodes_power: wire.pull_output_nodes_power,
                low_priority_power: wire.low_priority_power,
                max_quality_steps: wire.max_quality_steps,
                default_quality: wire.default_quality.unwrap_or_else(|| "normal".to_string()),
            }),
            nodes: wire
                .nodes
                .unwrap_or_default()
                .into_iter()
                .filter_map(NodeWire::into_document)
                .collect(),
            links: wire
                .node_links
                .unwrap_or_default()
                .into_iter()
                .map(|l| LinkDocument {
                    supplier_id: l.supplier_id,
                    consumer_id: l.consumer_id,
                    item: l.item.unwrap_or_else(|| ITEM_ERROR.to_string()),
                    quality: l.quality.unwrap_or_else(|| QUALITY_ERROR.to_string()),
                })
                .collect(),
        }
    }
}

impl From<&GraphDocument> for GraphWire {
    fn from(document: &GraphDocument) -> Self {
        let solver = document.solver.as_ref();
        GraphWire {
            version: document.version,
            object: Some(GRAPH_OBJECT.to_string()),
            enable_extra_productivity_for_non_miners: solver
                .is_some_and(|s| s.enable_extra_productivity_for_non_miners),
            default_node_direction: solver.map_or(0, |s| direction_out(s.default_node_direction)),
            pull_output_nodes: solver.is_some_and(|s| s.pull_output_nodes),
            pull_output_nodes_power: solver.map_or(1.0, |s| s.pull_output_nodes_power),
            low_priority_power: solver.map_or(2.0, |s| s.low_priority_power),
            max_quality_steps: solver.map_or(0, |s| s.max_quality_steps),
            default_quality: Some(solver.map_or_else(|| "normal".to_string(), |s| s.default_quality.clone())),
            included_items: Some(document.included_items.clone()),
            included_recipes: Some(
                document
                    .included_recipes
                    .iter()
                    .map(|r| RecipeShortWire {
                        name: Some(r.name.clone()),
                        recipe_id: r.recipe_id,
                        is_missing: r.is_missing,
                        ingredients: Some(Amounts(r.ingredients.clone())),
                        products: Some(Amounts(r.products.clone())),
                    })
                    .collect(),
            ),
            included_plant_processes: Some(
                document
                    .included_plant_processes
                    .iter()
                    .map(|p| PlantShortWire {
                        name: Some(p.name.clone()),
                        plant_id: p.plant_id,
                        is_missing: p.is_missing,
                        products: Some(Amounts(p.products.clone())),
                    })
                    .collect(),
            ),
            included_assemblers: Some(document.included_assemblers.clone()),
            included_modules: Some(document.included_modules.clone()),
            included_beacons: Some(document.included_beacons.clone()),
            included_qualities: Some(
                document
                    .included_qualities
                    .iter()
                    .map(|(name, level)| QualityWire {
                        key: Some(name.clone()),
                        value: *level,
                    })
                    .collect(),
            ),
            nodes: Some(document.nodes.iter().map(NodeWire::from).collect()),
            node_links: Some(
                document
                    .links
                    .iter()
                    .map(|l| LinkWire {
                        supplier_id: l.supplier_id,
                        consumer_id: l.consumer_id,
                        item: Some(l.item.clone()),
                        quality: Some(l.quality.clone()),
                    })
                    .collect(),
            ),
        }
    }
}

/// `name|version` entries; a repeated name keeps its place and takes the later version.
fn parse_mods(entries: Vec<String>) -> Vec<(String, String)> {
    let mut mods: Vec<(String, String)> = Vec::new();
    for entry in entries {
        let mut parts = entry.split('|');
        let (Some(name), Some(version)) = (parts.next(), parts.next()) else {
            continue;
        };
        match mods.iter_mut().find(|(n, _)| n == name) {
            Some(known) => known.1 = version.to_string(),
            None => mods.push((name.to_string(), version.to_string())),
        }
    }
    mods
}

impl ViewerWire {
    /// `None` without a graph.
    pub(super) fn into_document(self) -> Option<ViewerDocument> {
        Some(ViewerDocument {
            version: self.version,
            saved_preset_name: self.saved_preset_name,
            included_mods: parse_mods(self.included_mods.unwrap_or_default()),
            graph: self.production_graph?.into(),
            ui: Some(ViewerUi {
                unit: self.unit,
                view_offset: parse_point(self.view_offset.as_deref()),
                view_scale: self.view_scale,
                extra_prod_for_non_miners: self.extra_prod_for_non_miners,
                assembler_selector_style: self.assembler_selector_style,
                module_selector_style: self.module_selector_style,
                fuel_priority_list: self.fuel_priority_list.unwrap_or_default(),
                enabled_recipes: self.enabled_recipes.unwrap_or_default(),
                enabled_assemblers: self.enabled_assemblers.unwrap_or_default(),
                enabled_modules: self.enabled_modules.unwrap_or_default(),
                enabled_beacons: self.enabled_beacons.unwrap_or_default(),
                old_import: self.old_import,
            }),
            annotations: self.annotations.unwrap_or_default(),
            annotation_dpi: self.annotation_dpi.unwrap_or(96),
        })
    }
}

impl From<&ViewerDocument> for ViewerWire {
    fn from(document: &ViewerDocument) -> Self {
        let mut wire = ViewerWire {
            version: document.version,
            object: Some(VIEWER_OBJECT.to_string()),
            saved_preset_name: document.saved_preset_name.clone(),
            included_mods: Some(
                document
                    .included_mods
                    .iter()
                    .map(|(name, version)| format!("{name}|{version}"))
                    .collect(),
            ),
            production_graph: Some(GraphWire::from(&document.graph)),
            ..ViewerWire::default()
        };
        if let Some(ui) = &document.ui {
            wire.unit = ui.unit;
            wire.view_offset = Some(format_point(ui.view_offset));
            wire.view_scale = ui.view_scale;
            wire.extra_prod_for_non_miners = ui.extra_prod_for_non_miners;
            wire.assembler_selector_style = ui.assembler_selector_style;
            wire.module_selector_style = ui.module_selector_style;
            wire.fuel_priority_list = Some(ui.fuel_priority_list.clone());
            wire.enabled_recipes = Some(ui.enabled_recipes.clone());
            wire.enabled_assemblers = Some(ui.enabled_assemblers.clone());
            wire.enabled_modules = Some(ui.enabled_modules.clone());
            wire.enabled_beacons = Some(ui.enabled_beacons.clone());
            wire.old_import = ui.old_import;
        }
        if !document.annotations.is_empty() {
            wire.annotations = Some(document.annotations.clone());
            wire.annotation_dpi = Some(document.annotation_dpi);
        }
        wire
    }
}

impl NodeCopyWire {
    /// `None` unless this is a current set of copy options naming an assembler and quality.
    pub(super) fn into_document(self) -> Option<NodeCopyDocument> {
        if self.version != SAVE_VERSION || self.object.as_deref() != Some(NODE_COPY_OBJECT) {
            return None;
        }
        Some(NodeCopyDocument {
            version: SAVE_VERSION,
            assembler: self.assembler.filter(|a| !a.is_empty())?,
            assembler_quality: self.assembler_quality.filter(|q| !q.is_empty())?,
            neighbour_count: self.neighbours,
            extra_productivity_bonus: self.extra_productivity,
            assembler_modules: modules_in(self.a_modules),
            beacon_modules: modules_in(self.b_modules),
            fuel: self.fuel,
            beacon: self.beacon,
            beacon_quality: self.beacon_quality,
            beacon_count: self.beacon_count,
            beacons_per_assembler: self.beacons_pa,
            beacons_const: self.beacons_c,
        })
    }
}

impl From<&NodeCopyDocument> for NodeCopyWire {
    fn from(document: &NodeCopyDocument) -> Self {
        let mut wire = NodeCopyWire {
            version: document.version,
            object: Some(NODE_COPY_OBJECT.to_string()),
            assembler: Some(document.assembler.clone()),
            assembler_quality: Some(document.assembler_quality.clone()),
            neighbours: document.neighbour_count,
            extra_productivity: document.extra_productivity_bonus,
            a_modules: Some(modules_out(&document.assembler_modules)),
            b_modules: Some(modules_out(&document.beacon_modules)),
            fuel: document.fuel.clone(),
            ..NodeCopyWire::default()
        };
        if let (Some(beacon), Some(quality)) = (&document.beacon, &document.beacon_quality) {
            wire.beacon = Some(beacon.clone());
            wire.beacon_quality = Some(quality.clone());
            wire.beacon_count = document.beacon_count;
            wire.beacons_pa = document.beacons_per_assembler;
            wire.beacons_c = document.beacons_const;
        }
        wire
    }
}

impl KeyNodeWire {
    pub(super) fn into_document(self) -> Option<KeyNodeClipboard> {
        Some(KeyNodeClipboard {
            key_node: self.item1,
            title: self.item2?,
        })
    }
}

impl From<&KeyNodeClipboard> for KeyNodeWire {
    fn from(document: &KeyNodeClipboard) -> Self {
        KeyNodeWire {
            item1: document.key_node,
            item2: Some(document.title.clone()),
        }
    }
}
