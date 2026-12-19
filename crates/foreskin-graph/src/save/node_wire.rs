//! The JSON shape of a node, with what it shares with the other shapes (modules, points).

use serde::{Deserialize, Serialize};

use super::document::{CarrierDocument, ModuleRef, NodeData, NodeDocument, RecipeData};
use super::stj::{number, optional_number};
use crate::nodes::{NodeDirection, Point, RateType};

pub(super) const ITEM_ERROR: &str = "ItemNameError";
pub(super) const QUALITY_ERROR: &str = "QualityError";

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub(super) struct ModuleWire {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    quality: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub(super) struct CarrierWire {
    /// `"Input"` or `"Output"`.
    side: String,
    item: String,
    quality: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    belt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    inserter: Option<String>,
}

fn carriers_in(list: Vec<CarrierWire>) -> Vec<CarrierDocument> {
    list.into_iter()
        .filter(|c| c.belt.is_some() || c.inserter.is_some())
        .filter_map(|c| {
            let output = match c.side.as_str() {
                "Output" => true,
                "Input" => false,
                _ => return None,
            };
            Some(CarrierDocument {
                output,
                item: c.item,
                quality: c.quality,
                belt: c.belt,
                inserter: c.inserter,
            })
        })
        .collect()
}

fn carriers_out(list: &[CarrierDocument]) -> Vec<CarrierWire> {
    list.iter()
        .map(|c| CarrierWire {
            side: if c.output { "Output" } else { "Input" }.to_string(),
            item: c.item.clone(),
            quality: c.quality.clone(),
            belt: c.belt.clone(),
            inserter: c.inserter.clone(),
        })
        .collect()
}

fn is_zero(value: &i32) -> bool {
    *value == 0
}

/// One shape for all node types, told apart by `NodeType`.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub(super) struct NodeWire {
    #[serde(rename = "NodeID", deserialize_with = "number")]
    node_id: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    location: Option<String>,
    #[serde(deserialize_with = "number")]
    node_type: i32,
    #[serde(deserialize_with = "number")]
    rate_type: i32,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "optional_number")]
    desired_set_value: Option<f64>,
    #[serde(deserialize_with = "number")]
    direction: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    key_node: Option<String>,
    /// Not in Foreman: left out unless set, so that other files are written unchanged.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    completed: bool,
    /// Not in Foreman either; left out unless a tab has one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    carrier_overrides: Vec<CarrierWire>,
    #[serde(skip_serializing_if = "Option::is_none")]
    item: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    base_quality: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "optional_number")]
    desired_rate: Option<f64>,
    s_draw: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    input_item: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    output_item: Option<String>,
    #[serde(rename = "PlantProcessID", deserialize_with = "number")]
    plant_process_id: i64,
    #[serde(rename = "RecipeID", deserialize_with = "number")]
    recipe_id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    recipe_quality: Option<String>,
    #[serde(deserialize_with = "number")]
    neighbours: f64,
    #[serde(deserialize_with = "number")]
    extra_productivity: f64,
    #[serde(skip_serializing_if = "is_zero", deserialize_with = "number")]
    low_priority: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    assembler: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    assembler_quality: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    assembler_modules: Option<Vec<ModuleWire>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fuel: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    burnt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    beacon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    beacon_quality: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    beacon_modules: Option<Vec<ModuleWire>>,
    #[serde(deserialize_with = "number")]
    beacon_count: f64,
    #[serde(deserialize_with = "number")]
    beacons_per_assembler: f64,
    #[serde(deserialize_with = "number")]
    beacons_const: f64,
}

/// `"x, y"`; anything else is the origin.
pub(super) fn parse_point(text: Option<&str>) -> Point {
    let parse = || {
        let mut parts = text?.split(',').map(|part| part.trim().parse::<i32>().ok());
        Some(Point::new(parts.next()??, parts.next()??))
    };
    parse().unwrap_or_default()
}

pub(super) fn format_point(point: Point) -> String {
    format!("{}, {}", point.x, point.y)
}

pub(super) fn modules_in(modules: Option<Vec<ModuleWire>>) -> Vec<ModuleRef> {
    modules
        .unwrap_or_default()
        .into_iter()
        .map(|m| ModuleRef {
            name: m.name.unwrap_or_default(),
            quality: m.quality.unwrap_or_default(),
        })
        .collect()
}

pub(super) fn modules_out(modules: &[ModuleRef]) -> Vec<ModuleWire> {
    modules
        .iter()
        .map(|m| ModuleWire {
            name: Some(m.name.clone()),
            quality: Some(m.quality.clone()),
        })
        .collect()
}

pub(super) fn direction_in(value: i32) -> NodeDirection {
    if value == 1 {
        NodeDirection::Down
    } else {
        NodeDirection::Up
    }
}

pub(super) fn direction_out(direction: NodeDirection) -> i32 {
    match direction {
        NodeDirection::Up => 0,
        NodeDirection::Down => 1,
    }
}

impl NodeWire {
    /// `None` for an unknown node type.
    pub(super) fn into_document(self) -> Option<NodeDocument> {
        let item = |name: Option<String>| name.unwrap_or_else(|| ITEM_ERROR.to_string());
        let quality = self.base_quality.unwrap_or_else(|| QUALITY_ERROR.to_string());
        let data = match self.node_type {
            0 => NodeData::Supplier {
                item: item(self.item),
                quality,
                desired_rate_per_sec: self.desired_rate,
            },
            1 => NodeData::Consumer {
                item: item(self.item),
                quality,
                desired_rate_per_sec: self.desired_rate,
            },
            2 => NodeData::Passthrough {
                item: item(self.item),
                quality,
                desired_rate_per_sec: self.desired_rate,
                simple_draw: self.s_draw,
            },
            3 => NodeData::Recipe(Box::new(RecipeData {
                recipe_id: self.recipe_id,
                recipe_quality: self.recipe_quality.unwrap_or_else(|| "normal".to_string()),
                neighbour_count: self.neighbours,
                extra_productivity_bonus: self.extra_productivity,
                low_priority: self.low_priority != 0,
                assembler: self.assembler.unwrap_or_default(),
                assembler_quality: self.assembler_quality.unwrap_or_else(|| "normal".to_string()),
                assembler_modules: modules_in(self.assembler_modules),
                fuel: self.fuel,
                burnt: self.burnt,
                beacon: self.beacon,
                beacon_quality: self.beacon_quality,
                beacon_modules: modules_in(self.beacon_modules),
                beacon_count: self.beacon_count,
                beacons_per_assembler: self.beacons_per_assembler,
                beacons_const: self.beacons_const,
            })),
            4 => NodeData::Spoil {
                input: item(self.input_item),
                output: item(self.output_item),
                quality,
            },
            5 => NodeData::Plant {
                process_id: self.plant_process_id,
                quality,
            },
            _ => return None,
        };
        Some(NodeDocument {
            node_id: self.node_id,
            location: parse_point(self.location.as_deref()),
            rate_type: if self.rate_type == 1 {
                RateType::Manual
            } else {
                RateType::Auto
            },
            desired_set_value: self.desired_set_value,
            direction: direction_in(self.direction),
            key_node_title: self.key_node,
            completed: self.completed,
            carrier_overrides: carriers_in(self.carrier_overrides),
            data,
        })
    }
}

impl From<&NodeDocument> for NodeWire {
    fn from(node: &NodeDocument) -> Self {
        let manual = node.rate_type == RateType::Manual;
        let mut wire = NodeWire {
            node_id: node.node_id,
            location: Some(format_point(node.location)),
            rate_type: i32::from(manual),
            desired_set_value: node.desired_set_value.filter(|_| manual),
            direction: direction_out(node.direction),
            key_node: node.key_node_title.clone(),
            completed: node.completed,
            carrier_overrides: carriers_out(&node.carrier_overrides),
            ..NodeWire::default()
        };
        match &node.data {
            NodeData::Supplier {
                item,
                quality,
                desired_rate_per_sec,
            } => {
                wire.node_type = 0;
                wire.item = Some(item.clone());
                wire.base_quality = Some(quality.clone());
                wire.desired_rate = *desired_rate_per_sec;
            }
            NodeData::Consumer {
                item,
                quality,
                desired_rate_per_sec,
            } => {
                wire.node_type = 1;
                wire.item = Some(item.clone());
                wire.base_quality = Some(quality.clone());
                wire.desired_rate = *desired_rate_per_sec;
            }
            NodeData::Passthrough {
                item,
                quality,
                desired_rate_per_sec,
                simple_draw,
            } => {
                wire.node_type = 2;
                wire.item = Some(item.clone());
                wire.base_quality = Some(quality.clone());
                wire.desired_rate = *desired_rate_per_sec;
                wire.s_draw = *simple_draw;
            }
            NodeData::Recipe(recipe) => {
                wire.node_type = 3;
                wire.recipe_id = recipe.recipe_id;
                wire.recipe_quality = Some(recipe.recipe_quality.clone());
                wire.neighbours = recipe.neighbour_count;
                wire.extra_productivity = recipe.extra_productivity_bonus;
                wire.low_priority = i32::from(recipe.low_priority);
                wire.assembler = Some(recipe.assembler.clone());
                wire.assembler_quality = Some(recipe.assembler_quality.clone());
                wire.assembler_modules = Some(modules_out(&recipe.assembler_modules));
                wire.fuel = recipe.fuel.clone();
                wire.burnt = recipe.burnt.clone();
                if let (Some(beacon), Some(quality)) = (&recipe.beacon, &recipe.beacon_quality) {
                    wire.beacon = Some(beacon.clone());
                    wire.beacon_quality = Some(quality.clone());
                    wire.beacon_modules = Some(modules_out(&recipe.beacon_modules));
                    wire.beacon_count = recipe.beacon_count;
                    wire.beacons_per_assembler = recipe.beacons_per_assembler;
                    wire.beacons_const = recipe.beacons_const;
                }
            }
            NodeData::Spoil { input, output, quality } => {
                wire.node_type = 4;
                wire.input_item = Some(input.clone());
                wire.output_item = Some(output.clone());
                wire.base_quality = Some(quality.clone());
            }
            NodeData::Plant { process_id, quality } => {
                wire.node_type = 5;
                wire.plant_process_id = *process_id;
                wire.base_quality = Some(quality.clone());
            }
        }
        wire
    }
}
