//! Copying an assembler setup to other recipe nodes (`NodeCopyOptions.cs` and the paste menu of
//! `RecipeNodeElement`).

use foreskin_data::model::{DataCache, EntityKind, ModuleId};

use super::{ModuleTarget, Session};
use crate::nodes::{NodeId, NodeKind, RecipeNode};
use crate::quality::ModuleQualityPair;
use crate::save::{NodeCopyOptions, read_node_copy_options, write_node_copy_options};

/// Which parts of copied options can go to any of the target nodes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PasteAvailability {
    pub assembler: bool,
    pub extra_productivity_miners: bool,
    pub extra_productivity_non_miners: bool,
    pub fuel: bool,
    pub modules: bool,
    /// Both the beacon and the beacon modules entry.
    pub beacon: bool,
}

impl PasteAvailability {
    /// Whether the paste menu is shown at all.
    pub fn any(&self) -> bool {
        self.assembler || self.fuel || self.modules || self.beacon
    }
}

/// The checked entries of the paste menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PasteSelection {
    pub assembler: bool,
    pub extra_productivity_miners: bool,
    pub extra_productivity_non_miners: bool,
    pub fuel: bool,
    pub modules: bool,
    pub beacon: bool,
    pub beacon_modules: bool,
}

impl Default for PasteSelection {
    fn default() -> Self {
        Self {
            assembler: true,
            extra_productivity_miners: true,
            extra_productivity_non_miners: true,
            fuel: true,
            modules: true,
            beacon: true,
            beacon_modules: true,
        }
    }
}

/// The modules both the recipe and the assembler take.
fn takes(data: &DataCache, node: &RecipeNode, module: ModuleId) -> bool {
    data[node.recipe().recipe].assembler_modules.contains(module) && data[node.assembler()].modules.contains(module)
}

impl Session {
    fn recipe_nodes<'a>(&'a self, ids: &'a [NodeId]) -> impl Iterator<Item = &'a RecipeNode> {
        ids.iter().filter_map(|&id| match self.graph.node(id)?.kind() {
            NodeKind::Recipe(node) => Some(&**node),
            _ => None,
        })
    }

    /// "Copy this assembler's options"; `None` unless `id` is a recipe node.
    pub fn copy_node_options(&self, id: NodeId) -> Option<String> {
        let ids = [id];
        let node = self.recipe_nodes(&ids).next()?;
        let document = NodeCopyOptions::from_node(node).to_document(&self.data);
        Some(write_node_copy_options(&document, false))
    }

    /// The options in clipboard text, if it holds usable ones.
    pub fn read_node_options(&self, json: &str) -> Option<NodeCopyOptions> {
        NodeCopyOptions::from_document(&self.data, &read_node_copy_options(json)?)
    }

    pub fn paste_availability(&self, ids: &[NodeId], options: &NodeCopyOptions) -> PasteAvailability {
        let data = self.data();
        let pasted = options.assembler.assembler;
        let any = |test: &dyn Fn(&RecipeNode) -> bool| self.recipe_nodes(ids).any(test);

        let assembler = any(&|n| data[n.recipe().recipe].assemblers.contains(pasted));
        let miner = |n: &RecipeNode| data[n.assembler()].kind == EntityKind::Miner;
        let fuel = options.fuel.is_some_and(|fuel| {
            assembler
                || any(&|n| {
                    data[n.recipe().recipe]
                        .assemblers
                        .iter()
                        .any(|a| data[a].fuels.contains(fuel))
                })
        });
        let can_hold_modules = |n: &RecipeNode| {
            !data[n.recipe().recipe].assembler_modules.is_empty() && !data[n.assembler()].modules.is_empty()
        };
        PasteAvailability {
            assembler,
            extra_productivity_miners: any(&miner),
            extra_productivity_non_miners: self.graph.enable_extra_productivity_for_non_miners && any(&|n| !miner(n)),
            fuel,
            modules: !options.assembler_modules.is_empty()
                && (assembler || any(&|n| can_hold_modules(n) && data[n.assembler()].module_slots > 0)),
            beacon: options.beacon.is_some() && (assembler || any(&can_hold_modules)),
        }
    }

    /// "Paste selected options" on the recipe nodes among `ids`. Entries that are not available
    /// count as unchecked.
    pub fn paste_node_options(&mut self, ids: &[NodeId], options: &NodeCopyOptions, selection: PasteSelection) {
        let available = self.paste_availability(ids, options);
        let checked = PasteSelection {
            assembler: selection.assembler && available.assembler,
            extra_productivity_miners: selection.extra_productivity_miners && available.extra_productivity_miners,
            extra_productivity_non_miners: selection.extra_productivity_non_miners
                && available.extra_productivity_non_miners,
            fuel: selection.fuel && available.fuel,
            modules: selection.modules && available.modules,
            beacon: selection.beacon && available.beacon,
            beacon_modules: selection.beacon_modules && available.beacon,
        };
        for &id in ids {
            // Nodes other than recipe nodes are skipped.
            if self.graph.node(id).is_some() {
                let _ = self.paste_into(id, options, checked);
            }
        }
        self.recalculate();
    }

    fn paste_into(
        &mut self,
        id: NodeId,
        options: &NodeCopyOptions,
        checked: PasteSelection,
    ) -> Result<(), super::SessionError> {
        self.change_recipe(id, |data, node, fuels| {
            let pasted = options.assembler.assembler;
            if checked.assembler && data[node.recipe().recipe].assemblers.contains(pasted) {
                node.change_assembler(data, options.assembler, fuels);
                if data[node.assembler()].kind == EntityKind::Reactor {
                    node.set_neighbour_count(options.neighbour_count);
                }
            }

            let miner = data[node.assembler()].kind == EntityKind::Miner;
            if (checked.extra_productivity_miners && miner) || (checked.extra_productivity_non_miners && !miner) {
                node.set_extra_productivity_bonus(options.extra_productivity_bonus);
            }

            if checked.fuel
                && let Some(fuel) = options.fuel
                && data[node.assembler()].fuels.contains(fuel)
            {
                node.change_fuel(data, Some(fuel), fuels);
            }

            let all_fit =
                |modules: &[ModuleQualityPair], fits: &dyn Fn(ModuleId) -> bool| modules.iter().all(|m| fits(m.module));
            if checked.modules && all_fit(&options.assembler_modules, &|m| takes(data, node, m)) {
                node.set_modules(data, ModuleTarget::Assembler, &options.assembler_modules, true);
            }

            let recipe = &data[node.recipe().recipe];
            let assembler = &data[node.assembler()];
            if checked.beacon
                && let Some(beacon) = options.beacon
                && recipe.assembler_modules.iter().any(|m| assembler.modules.contains(m))
            {
                node.choose_beacon(data, Some(beacon));
                node.set_beacon_count(options.beacon_count);
                node.set_beacons_const(options.beacons_const);
                node.set_beacons_per_assembler(options.beacons_per_assembler);
            }

            if checked.beacon_modules
                && let Some(beacon) = node.beacon()
                && all_fit(&options.beacon_modules, &|m| {
                    takes(data, node, m) && data[beacon.beacon].modules.contains(m)
                })
            {
                node.set_modules(data, ModuleTarget::Beacon, &options.beacon_modules, true);
            }
        })
    }
}
