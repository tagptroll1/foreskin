//! The setup of a recipe node as copied between nodes (`NodeCopyOptions.cs`).

use foreskin_data::model::{DataCache, DataObject, ItemId, QualityId};

use super::SAVE_VERSION;
use super::document::{ModuleRef, NodeCopyDocument};
use crate::nodes::RecipeNode;
use crate::quality::{AssemblerQualityPair, BeaconQualityPair, ModuleQualityPair};

#[derive(Debug, Clone, PartialEq)]
pub struct NodeCopyOptions {
    pub assembler: AssemblerQualityPair,
    pub assembler_modules: Vec<ModuleQualityPair>,
    pub fuel: Option<ItemId>,
    pub neighbour_count: f64,
    pub extra_productivity_bonus: f64,
    pub beacon: Option<BeaconQualityPair>,
    pub beacon_modules: Vec<ModuleQualityPair>,
    pub beacon_count: f64,
    pub beacons_per_assembler: f64,
    pub beacons_const: f64,
}

/// The loaded or missing quality of this name, else the default one.
fn quality(data: &DataCache, name: &str) -> QualityId {
    data.qualities()
        .get(name)
        .or_else(|| data.missing_qualities().get(name))
        .copied()
        .unwrap_or_else(|| data.default_quality())
}

/// The loaded modules among `modules`.
fn resolve_modules(data: &DataCache, modules: &[ModuleRef]) -> Vec<ModuleQualityPair> {
    modules
        .iter()
        .filter_map(|m| {
            let &module = data.modules().get(&m.name)?;
            Some(ModuleQualityPair::new(module, quality(data, &m.quality)))
        })
        .collect()
}

impl NodeCopyOptions {
    pub fn from_node(node: &RecipeNode) -> Self {
        Self {
            assembler: node.selected_assembler(),
            assembler_modules: node.assembler_modules().to_vec(),
            fuel: node.fuel(),
            neighbour_count: node.neighbour_count(),
            extra_productivity_bonus: node.extra_productivity_bonus(),
            beacon: node.beacon(),
            beacon_modules: node.beacon_modules().to_vec(),
            beacon_count: node.beacon_count(),
            beacons_per_assembler: node.beacons_per_assembler(),
            beacons_const: node.beacons_const(),
        }
    }

    /// `None` if the assembler or beacon is not in the preset.
    pub fn from_document(data: &DataCache, document: &NodeCopyDocument) -> Option<Self> {
        let &assembler = data.assemblers().get(&document.assembler)?;
        let beacon = match &document.beacon {
            Some(name) => {
                let &beacon = data.beacons().get(name)?;
                let name = document.beacon_quality.as_deref().unwrap_or("");
                Some(BeaconQualityPair::new(beacon, quality(data, name)))
            }
            None => None,
        };
        let with_beacon = |value| if beacon.is_some() { value } else { 0.0 };
        Some(Self {
            assembler: AssemblerQualityPair::new(assembler, quality(data, &document.assembler_quality)),
            assembler_modules: resolve_modules(data, &document.assembler_modules),
            fuel: document.fuel.as_ref().and_then(|f| data.items().get(f).copied()),
            neighbour_count: document.neighbour_count,
            extra_productivity_bonus: document.extra_productivity_bonus,
            beacon,
            beacon_modules: resolve_modules(data, &document.beacon_modules),
            beacon_count: with_beacon(document.beacon_count),
            beacons_per_assembler: with_beacon(document.beacons_per_assembler),
            beacons_const: with_beacon(document.beacons_const),
        })
    }

    pub fn to_document(&self, data: &DataCache) -> NodeCopyDocument {
        let modules = |list: &[ModuleQualityPair]| -> Vec<ModuleRef> {
            list.iter()
                .map(|m| ModuleRef {
                    name: data[m.module].name().to_string(),
                    quality: data[m.quality].name().to_string(),
                })
                .collect()
        };
        NodeCopyDocument {
            version: SAVE_VERSION,
            assembler: data[self.assembler.assembler].name().to_string(),
            assembler_quality: data[self.assembler.quality].name().to_string(),
            neighbour_count: self.neighbour_count,
            extra_productivity_bonus: self.extra_productivity_bonus,
            assembler_modules: modules(&self.assembler_modules),
            beacon_modules: modules(&self.beacon_modules),
            fuel: self.fuel.map(|f| data[f].name().to_string()),
            beacon: self.beacon.map(|b| data[b.beacon].name().to_string()),
            beacon_quality: self.beacon.map(|b| data[b.quality].name().to_string()),
            beacon_count: self.beacon_count,
            beacons_per_assembler: self.beacons_per_assembler,
            beacons_const: self.beacons_const,
        }
    }
}
