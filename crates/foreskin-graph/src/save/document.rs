//! What a save holds, by name and saved id (`GraphSaveDocuments.cs`).

use foreskin_data::model::{PlantShort, RecipeShort};

use super::Annotation;
use crate::nodes::{NodeDirection, Point, RateType};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleRef {
    pub name: String,
    pub quality: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkDocument {
    pub supplier_id: i32,
    pub consumer_id: i32,
    pub item: String,
    pub quality: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodeDocument {
    pub node_id: i32,
    pub location: Point,
    pub rate_type: RateType,
    /// Only written for a manual rate.
    pub desired_set_value: Option<f64>,
    pub direction: NodeDirection,
    /// Set for key nodes.
    pub key_node_title: Option<String>,
    /// Foreskin's own build progress mark; Foreman ignores the field.
    pub completed: bool,
    /// Foreskin's per-tab belt / inserter choices; Foreman ignores the field.
    pub carrier_overrides: Vec<CarrierDocument>,
    pub data: NodeData,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarrierDocument {
    pub output: bool,
    pub item: String,
    pub quality: String,
    pub belt: Option<String>,
    pub inserter: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum NodeData {
    Supplier {
        item: String,
        quality: String,
        desired_rate_per_sec: Option<f64>,
    },
    Consumer {
        item: String,
        quality: String,
        /// Found in files of earlier Foreman releases; kept, not used.
        desired_rate_per_sec: Option<f64>,
    },
    Passthrough {
        item: String,
        quality: String,
        desired_rate_per_sec: Option<f64>,
        simple_draw: bool,
    },
    Recipe(Box<RecipeData>),
    Spoil {
        input: String,
        output: String,
        quality: String,
    },
    Plant {
        process_id: i64,
        quality: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecipeData {
    pub recipe_id: i64,
    pub recipe_quality: String,
    pub neighbour_count: f64,
    pub extra_productivity_bonus: f64,
    pub low_priority: bool,
    pub assembler: String,
    pub assembler_quality: String,
    pub assembler_modules: Vec<ModuleRef>,
    pub fuel: Option<String>,
    pub burnt: Option<String>,
    /// The beacon fields are only written when there is a beacon and its quality.
    pub beacon: Option<String>,
    pub beacon_quality: Option<String>,
    pub beacon_modules: Vec<ModuleRef>,
    pub beacon_count: f64,
    pub beacons_per_assembler: f64,
    pub beacons_const: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SolverSettings {
    pub enable_extra_productivity_for_non_miners: bool,
    pub default_node_direction: NodeDirection,
    pub pull_output_nodes: bool,
    pub pull_output_nodes_power: f64,
    pub low_priority_power: f64,
    pub max_quality_steps: u32,
    pub default_quality: String,
}

/// A graph, or a part of one.
#[derive(Debug, Clone, PartialEq)]
pub struct GraphDocument {
    pub version: i32,
    pub included_items: Vec<String>,
    /// Name and level.
    pub included_qualities: Vec<(String, i32)>,
    pub included_recipes: Vec<RecipeShort>,
    pub included_plant_processes: Vec<PlantShort>,
    pub included_assemblers: Vec<String>,
    pub included_modules: Vec<String>,
    pub included_beacons: Vec<String>,
    /// Always set by reading.
    pub solver: Option<SolverSettings>,
    pub nodes: Vec<NodeDocument>,
    pub links: Vec<LinkDocument>,
}

/// The settings of the view that a graph file stores. Enum values are kept as saved.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewerUi {
    /// [`RateUnit`](crate::graph::RateUnit) by position.
    pub unit: i32,
    pub view_offset: Point,
    pub view_scale: f32,
    pub extra_prod_for_non_miners: bool,
    pub assembler_selector_style: i32,
    pub module_selector_style: i32,
    pub fuel_priority_list: Vec<String>,
    pub enabled_recipes: Vec<String>,
    pub enabled_assemblers: Vec<String>,
    pub enabled_modules: Vec<String>,
    pub enabled_beacons: Vec<String>,
    pub old_import: bool,
}

/// A whole graph file.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewerDocument {
    pub version: i32,
    pub saved_preset_name: Option<String>,
    /// Name and version.
    pub included_mods: Vec<(String, String)>,
    pub graph: GraphDocument,
    /// Always set by reading.
    pub ui: Option<ViewerUi>,
    pub annotations: Vec<Annotation>,
    /// Only written with annotations.
    pub annotation_dpi: i32,
}

/// The setup of a recipe node, as copied to the clipboard.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeCopyDocument {
    pub version: i32,
    pub assembler: String,
    pub assembler_quality: String,
    pub neighbour_count: f64,
    pub extra_productivity_bonus: f64,
    pub assembler_modules: Vec<ModuleRef>,
    pub beacon_modules: Vec<ModuleRef>,
    pub fuel: Option<String>,
    pub beacon: Option<String>,
    pub beacon_quality: Option<String>,
    pub beacon_count: f64,
    pub beacons_per_assembler: f64,
    pub beacons_const: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyNodeClipboard {
    pub key_node: bool,
    pub title: String,
}
