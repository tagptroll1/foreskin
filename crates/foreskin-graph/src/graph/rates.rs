//! Flow rates of nodes and links, per second inside and in the graph's rate unit outside.

use foreskin_data::model::DataCache;

use super::{Graph, MAX_FACTORIES, MAX_INVENTORY_SLOTS, MAX_SET_FLOW, MAX_TILES};
use crate::links::LinkId;
use crate::nodes::{NodeId, NodeKind, RateType};
use crate::quality::ItemQualityPair;

impl Graph {
    pub fn actual_rate(&self, id: NodeId) -> f64 {
        self[id].actual_rate_per_sec * self.rate_unit.multiplier()
    }

    /// The rate the user asked for, in the graph's rate unit. Recipe, spoil and plant nodes
    /// derive it from their set value, see [`Graph::desired_rate_per_sec`].
    pub fn desired_rate(&self, data: &DataCache, id: NodeId) -> f64 {
        self.desired_rate_per_sec(data, id) * self.rate_unit.multiplier()
    }

    /// The rate the user asked for, per second. For recipe, spoil and plant nodes it follows
    /// from the number of assemblers, inventory slots or farming tiles set.
    pub fn desired_rate_per_sec(&self, data: &DataCache, id: NodeId) -> f64 {
        let node = &self[id];
        let set_value = node.desired_set_value;
        match node.kind() {
            NodeKind::Recipe(recipe) => recipe.desired_rate_per_sec(data, self.rate_unit.multiplier(), set_value),
            NodeKind::Spoil(spoil) => spoil.desired_rate_per_sec(data, set_value),
            NodeKind::Plant(plant) => plant.desired_rate_per_sec(data, set_value),
            NodeKind::Supplier(_) | NodeKind::Consumer(_) | NodeKind::Passthrough(_) => node.desired_rate_per_sec,
        }
    }

    /// The solved counterpart of [`Graph::desired_set_value`]: a flow rate for supplier,
    /// consumer and passthrough nodes, else the number of assemblers, inventory slots or
    /// farming tiles.
    pub fn actual_set_value(&self, data: &DataCache, id: NodeId) -> f64 {
        let node = &self[id];
        let rate = node.actual_rate_per_sec;
        match node.kind() {
            NodeKind::Recipe(recipe) => recipe.actual_set_value(data, self.rate_unit.multiplier(), rate),
            NodeKind::Spoil(spoil) => spoil.actual_set_value(data, rate),
            NodeKind::Plant(plant) => plant.actual_set_value(data, rate),
            NodeKind::Supplier(_) | NodeKind::Consumer(_) | NodeKind::Passthrough(_) => self.actual_rate(id),
        }
    }

    pub fn desired_set_value(&self, data: &DataCache, id: NodeId) -> f64 {
        match self[id].kind() {
            NodeKind::Recipe(_) | NodeKind::Spoil(_) | NodeKind::Plant(_) => self[id].desired_set_value,
            NodeKind::Supplier(_) | NodeKind::Consumer(_) | NodeKind::Passthrough(_) => self.desired_rate(data, id),
        }
    }

    pub fn max_desired_set_value(&self, id: NodeId) -> f64 {
        match self[id].kind() {
            NodeKind::Recipe(_) => MAX_FACTORIES,
            NodeKind::Spoil(_) => MAX_INVENTORY_SLOTS,
            NodeKind::Plant(_) => MAX_TILES,
            NodeKind::Supplier(_) | NodeKind::Consumer(_) | NodeKind::Passthrough(_) => MAX_SET_FLOW,
        }
    }

    pub fn set_value_description(&self, id: NodeId) -> String {
        match self[id].kind() {
            NodeKind::Recipe(_) => "# of Assemblers:".to_string(),
            NodeKind::Spoil(_) => "Number of inventory slots".to_string(),
            NodeKind::Plant(_) => "Number of farming tiles".to_string(),
            NodeKind::Supplier(_) | NodeKind::Consumer(_) | NodeKind::Passthrough(_) => {
                format!("Item Flowrate (per {})", self.rate_unit.name())
            }
        }
    }

    /// Stores a solver result (per second) and marks the node solved.
    pub fn set_solved_rate(&mut self, id: NodeId, rate_per_sec: f64) {
        if let Some(node) = self.nodes.get_mut(&id) {
            node.actual_rate_per_sec = rate_per_sec;
            node.clean = true;
        }
    }

    pub fn set_link_throughput_per_sec(&mut self, id: LinkId, rate_per_sec: f64) {
        if let Some(link) = self.links.get_mut(&id) {
            link.throughput_per_sec = rate_per_sec;
        }
    }

    pub fn link_throughput(&self, id: LinkId) -> f64 {
        self[id].throughput_per_sec * self.rate_unit.multiplier()
    }

    /// Rate at which the node consumes `item` (may differ from the desired rate); `None` for
    /// nodes that cannot consume it.
    pub fn consume_rate(&self, id: NodeId, item: ItemQualityPair) -> Option<f64> {
        match self[id].kind() {
            NodeKind::Consumer(_) | NodeKind::Passthrough(_) | NodeKind::Spoil(_) | NodeKind::Plant(_) => {
                Some(self.actual_rate(id))
            }
            NodeKind::Recipe(recipe) => recipe.input_rate_for(item).map(|rate| rate * self.actual_rate(id)),
            NodeKind::Supplier(_) => None,
        }
    }

    /// Rate at which the node supplies `item`; `None` for nodes that cannot supply it. A
    /// supplier with a manual rate reports the desired one.
    pub fn supply_rate(&self, id: NodeId, item: ItemQualityPair) -> Option<f64> {
        match self[id].kind() {
            NodeKind::Supplier(_) if self[id].rate_type == RateType::Manual => {
                Some(self[id].desired_rate_per_sec * self.rate_unit.multiplier())
            }
            NodeKind::Supplier(_) | NodeKind::Passthrough(_) | NodeKind::Spoil(_) => Some(self.actual_rate(id)),
            NodeKind::Plant(plant) => plant.output_rate_for(item).map(|rate| rate * self.actual_rate(id)),
            NodeKind::Recipe(recipe) => recipe.output_rate_for(item).map(|rate| rate * self.actual_rate(id)),
            NodeKind::Consumer(_) => None,
        }
    }

    /// Total taken from the node's output of `item` by its links.
    pub fn supply_used_rate(&self, id: NodeId, item: ItemQualityPair) -> f64 {
        self[id]
            .output_links
            .iter()
            .filter(|&&l| self[l].item == item)
            .fold(0.0, |sum, &l| sum + self.link_throughput(l))
    }

    /// Whether noticeably more of `item` is supplied than used: more than 0.1% when both are
    /// above 1, else more than 1%. Rates that are both below 0.0001 never count.
    pub fn is_item_overproducing(&self, id: NodeId, item: ItemQualityPair) -> bool {
        let Some(produced) = self.supply_rate(id, item) else {
            return false;
        };
        let used = self.supply_used_rate(id, item);
        // C# compares against float literals.
        let tolerance = f64::from(if produced > 1.0 && used > 1.0 {
            0.001_f32
        } else {
            0.01_f32
        });
        (produced != 0.0 || used != 0.0)
            && (produced >= 0.0001 || used >= 0.0001)
            && (used == 0.0 && produced != 0.0 || (produced - used) / used > tolerance)
    }

    pub fn is_overproducing(&self, id: NodeId) -> bool {
        self[id]
            .outputs()
            .iter()
            .any(|&item| self.is_item_overproducing(id, item))
    }

    pub fn manual_rate_not_met(&self, data: &DataCache, id: NodeId) -> bool {
        let node = &self[id];
        node.rate_type == RateType::Manual
            && (node.actual_rate_per_sec - self.desired_rate_per_sec(data, id)).abs() > 0.0001
    }
}
