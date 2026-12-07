//! The module commands of `RecipeNodeController`, its error and warning fixes, and the recipe
//! entries of the node menu.

use foreskin_data::model::{DataCache, DataObject, EntityKind};

use super::{Session, SessionError};
use crate::nodes::{NodeId, NodeKind, RecipeNode, Resolution};
use crate::quality::{ItemQualityPair, ModuleQualityPair};
use crate::selectors::FuelSelector;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleTarget {
    Assembler,
    Beacon,
}

/// A one-click fix offered for a node (`GetErrorResolutions`, `GetWarningResolutions`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fix {
    Graph(Resolution),
    AutoSelectAssembler,
    AutoSelectFuel,
    UpdateBurnResult,
    FixAssemblerModules,
    RemoveBeacon,
    FixBeaconModules,
    SwitchToEnabledAssembler,
    SwitchToValidFuel,
    RemoveErrorAssemblerModules,
    TurnOffBeacon,
    RemoveErrorBeaconModules,
    RemoveFuelLinks,
}

impl Fix {
    pub fn label(self) -> &'static str {
        match self {
            Self::Graph(resolution) => resolution.label(),
            Self::AutoSelectAssembler => "Auto-select assembler & quality",
            Self::AutoSelectFuel => "Auto-select fuel",
            Self::UpdateBurnResult => "Update burn result",
            Self::FixAssemblerModules => "Fix assembler modules",
            Self::RemoveBeacon => "Remove Beacon",
            Self::FixBeaconModules => "Fix beacon modules",
            Self::SwitchToEnabledAssembler => "Switch to enabled assembler",
            Self::SwitchToValidFuel => "Switch to valid fuel",
            Self::RemoveErrorAssemblerModules => "Remove error modules from assembler",
            Self::TurnOffBeacon => "Turn off beacon",
            Self::RemoveErrorBeaconModules => "Remove error modules from beacon",
            Self::RemoveFuelLinks => "Remove fuel links",
        }
    }
}

impl RecipeNode {
    fn module_list(&mut self, target: ModuleTarget) -> &mut Vec<ModuleQualityPair> {
        match target {
            ModuleTarget::Assembler => self.assembler_modules_mut(),
            ModuleTarget::Beacon => self.beacon_modules_mut(),
        }
    }

    /// The module slots of the assembler or beacon; `None` without a beacon.
    fn module_slots(&self, data: &DataCache, target: ModuleTarget) -> Option<usize> {
        let entity = match target {
            ModuleTarget::Assembler => self.assembler(),
            ModuleTarget::Beacon => self.beacon()?.beacon,
        };
        Some(usize::try_from(data[entity].module_slots).unwrap_or(0))
    }

    /// Replaces the modules. With `filter`, only modules that fit are taken, up to the slots.
    pub(super) fn set_modules(
        &mut self,
        data: &DataCache,
        target: ModuleTarget,
        modules: &[ModuleQualityPair],
        filter: bool,
    ) {
        self.module_list(target).clear();
        if !filter {
            self.module_list(target).extend_from_slice(modules);
            return;
        }
        let Some(slots) = self.module_slots(data, target) else {
            return;
        };
        let recipe = &data[self.recipe().recipe];
        let assembler = &data[self.assembler()];
        let beacon = match target {
            ModuleTarget::Assembler => None,
            ModuleTarget::Beacon => self.beacon().map(|b| &data[b.beacon]),
        };
        let fitting: Vec<ModuleQualityPair> = modules
            .iter()
            .copied()
            .filter(|m| {
                recipe.assembler_modules.contains(m.module)
                    && assembler.modules.contains(m.module)
                    && beacon.is_none_or(|b| b.modules.contains(m.module))
            })
            .take(slots)
            .collect();
        self.module_list(target).extend(fitting);
    }

    /// Drops the modules that are missing or do not fit, and any beyond the slots.
    fn fix_modules(&mut self, data: &DataCache, target: ModuleTarget) {
        let Some(slots) = self.module_slots(data, target) else {
            return;
        };
        let recipe = &data[self.recipe().recipe];
        let assembler = &data[self.assembler()];
        let beacon = match target {
            ModuleTarget::Assembler => None,
            ModuleTarget::Beacon => self.beacon().map(|b| &data[b.beacon]),
        };
        let list = self.module_list(target);
        list.retain(|m| {
            !data[m.module].is_missing
                && assembler.modules.contains(m.module)
                && recipe.assembler_modules.contains(m.module)
                && beacon.is_none_or(|b| b.modules.contains(m.module))
                && !data[m.quality].is_missing
        });
        list.truncate(slots);
    }

    fn remove_error_modules(&mut self, data: &DataCache, target: ModuleTarget) {
        self.module_list(target)
            .retain(|m| data[m.module].enabled() && data.is_module_available(m.module) && data[m.quality].enabled());
    }
}

impl Session {
    /// Changes a recipe node without recalculating.
    pub(super) fn change_recipe<R>(
        &mut self,
        id: NodeId,
        change: impl FnOnce(&DataCache, &mut RecipeNode, &mut FuelSelector) -> R,
    ) -> Result<R, SessionError> {
        let data = &*self.data;
        let mut fuels = std::mem::take(&mut self.graph.fuel_selector);
        let result = self.graph.edit_recipe(data, id, |node| change(data, node, &mut fuels));
        self.graph.fuel_selector = fuels;
        Ok(result?)
    }

    /// Changes a recipe node (the recipe editor's commands: see [`RecipeNode`]), drops the
    /// links that no longer fit and recalculates.
    pub fn edit_recipe<R>(
        &mut self,
        id: NodeId,
        change: impl FnOnce(&DataCache, &mut RecipeNode, &mut FuelSelector) -> R,
    ) -> Result<R, SessionError> {
        let result = self.change_recipe(id, change)?;
        self.recalculate();
        Ok(result)
    }

    pub fn add_module(
        &mut self,
        id: NodeId,
        target: ModuleTarget,
        module: ModuleQualityPair,
    ) -> Result<(), SessionError> {
        self.edit_recipe(id, |_, node, _| node.module_list(target).push(module))
    }

    /// Fills the free slots with `module`.
    pub fn fill_modules(
        &mut self,
        id: NodeId,
        target: ModuleTarget,
        module: ModuleQualityPair,
    ) -> Result<(), SessionError> {
        self.edit_recipe(id, |data, node, _| {
            if let Some(slots) = node.module_slots(data, target) {
                let list = node.module_list(target);
                if list.len() < slots {
                    list.resize(slots, module);
                }
            }
        })
    }

    pub fn remove_module_at(&mut self, id: NodeId, target: ModuleTarget, index: usize) -> Result<(), SessionError> {
        self.edit_recipe(id, |_, node, _| {
            let list = node.module_list(target);
            if index < list.len() {
                list.remove(index);
            }
        })
    }

    /// Removes every `module`.
    pub fn remove_modules(
        &mut self,
        id: NodeId,
        target: ModuleTarget,
        module: ModuleQualityPair,
    ) -> Result<(), SessionError> {
        self.edit_recipe(id, |_, node, _| node.module_list(target).retain(|&m| m != module))
    }

    pub fn set_modules(
        &mut self,
        id: NodeId,
        target: ModuleTarget,
        modules: &[ModuleQualityPair],
        filter: bool,
    ) -> Result<(), SessionError> {
        self.edit_recipe(id, |data, node, _| node.set_modules(data, target, modules, filter))
    }

    fn change_recipes(&mut self, ids: &[NodeId], change: impl Fn(&DataCache, &mut RecipeNode, &mut FuelSelector)) {
        for &id in ids {
            // Nodes other than recipe nodes are skipped.
            if self.graph.node(id).is_some() {
                let _ = self.change_recipe(id, &change);
            }
        }
        self.recalculate();
    }

    /// "Apply default assembler(s)".
    pub fn apply_default_assemblers(&mut self, ids: &[NodeId]) {
        let style = self.graph.assembler_style;
        self.change_recipes(ids, |data, node, fuels| node.auto_set_assembler(data, style, fuels));
    }

    /// "Apply default modules".
    pub fn apply_default_modules(&mut self, ids: &[NodeId]) {
        let style = self.graph.module_style;
        self.change_recipes(ids, |data, node, _| node.auto_set_assembler_modules(data, style));
    }

    /// "Remove modules".
    pub fn clear_assembler_modules(&mut self, ids: &[NodeId]) {
        self.change_recipes(ids, |_, node, _| node.assembler_modules_mut().clear());
    }

    /// "Remove beacons".
    pub fn clear_beacons(&mut self, ids: &[NodeId]) {
        self.change_recipes(ids, |_, node, _| node.clear_beacon());
    }

    pub fn error_fixes(&self, id: NodeId) -> Vec<Fix> {
        use crate::nodes::recipe_errors::*;

        let Some(node) = self.graph.node(id) else {
            return Vec::new();
        };
        let mut fixes = Vec::new();
        if let NodeKind::Recipe(recipe) = node.kind()
            && !recipe.error_set().contains(RECIPE_MISSING)
        {
            let set = recipe.error_set();
            let fuels = &self.data[recipe.assembler()].fuels;
            if set.intersects(ASSEMBLER_MISSING | ASSEMBLER_QUALITY_MISSING) {
                fixes.push(Fix::AutoSelectAssembler);
            }
            if set.intersects(FUEL_MISSING | INVALID_FUEL) && fuels.iter().any(|f| !self.data[f].is_missing) {
                fixes.push(Fix::AutoSelectFuel);
            }
            if set.contains(INVALID_FUEL_REMAINS) && recipe.fuel().is_some_and(|f| fuels.contains(f)) {
                fixes.push(Fix::UpdateBurnResult);
            }
            if set.intersects(A_MODULE_MISSING | A_MODULE_LIMIT_EXCEEDED | A_MODULE_QUALITY_MISSING) {
                fixes.push(Fix::FixAssemblerModules);
            }
            if set.intersects(BEACON_MISSING | BEACON_QUALITY_MISSING) {
                fixes.push(Fix::RemoveBeacon);
            }
            if set.intersects(B_MODULE_MISSING | B_MODULE_LIMIT_EXCEEDED | B_MODULE_QUALITY_MISSING) {
                fixes.push(Fix::FixBeaconModules);
            }
        }
        fixes.extend(self.graph.error_resolutions(id).into_iter().map(Fix::Graph));
        fixes
    }

    pub fn warning_fixes(&self, id: NodeId) -> Vec<Fix> {
        use crate::nodes::recipe_warnings::*;

        let Some(NodeKind::Recipe(recipe)) = self.graph.node(id).map(|n| n.kind()) else {
            return Vec::new();
        };
        let set = recipe.warning_set();
        let offered = [
            (
                Fix::SwitchToEnabledAssembler,
                set.intersects(ASSEMBLER_DISABLED | ASSEMBLER_UNAVAILABLE | ASSEMBLER_QUALITY_DISABLED)
                    && !set.contains(NO_AVAILABLE_ASSEMBLERS),
            ),
            (
                Fix::SwitchToValidFuel,
                set.intersects(FUEL_UNAVAILABLE | FUEL_UNCRAFTABLE) && !set.contains(NO_AVAILABLE_FUELS),
            ),
            (
                Fix::RemoveErrorAssemblerModules,
                set.intersects(A_MODULE_DISABLED | A_MODULE_UNAVAILABLE | A_MODULES_QUALITY_DISABLED),
            ),
            (Fix::TurnOffBeacon, set.intersects(BEACON_DISABLED | BEACON_UNAVAILABLE)),
            (
                Fix::RemoveErrorBeaconModules,
                set.intersects(B_MODULE_DISABLED | B_MODULE_UNAVAILABLE | B_MODULES_QUALITY_DISABLED),
            ),
            (
                Fix::RemoveFuelLinks,
                set.contains(TEMPERATURE_FLUID_BURNER_INVALID_LINKS) && recipe.fuel().is_some(),
            ),
        ];
        offered
            .into_iter()
            .filter_map(|(fix, applies)| applies.then_some(fix))
            .collect()
    }

    pub fn apply_fix(&mut self, id: NodeId, fix: Fix) -> Result<(), SessionError> {
        let style = self.graph.assembler_style;
        match fix {
            Fix::Graph(resolution) => self.graph.apply_resolution(&self.data, id, resolution)?,
            Fix::AutoSelectAssembler | Fix::SwitchToEnabledAssembler => {
                self.change_recipe(id, |data, node, fuels| node.auto_set_assembler(data, style, fuels))?;
            }
            Fix::AutoSelectFuel | Fix::SwitchToValidFuel => {
                self.change_recipe(id, |data, node, fuels| node.auto_set_fuel(data, fuels))?;
            }
            Fix::UpdateBurnResult => {
                self.change_recipe(id, |data, node, fuels| node.change_fuel(data, node.fuel(), fuels))?;
            }
            Fix::FixAssemblerModules => {
                self.change_recipe(id, |data, node, _| node.fix_modules(data, ModuleTarget::Assembler))?;
            }
            Fix::FixBeaconModules => {
                self.change_recipe(id, |data, node, _| node.fix_modules(data, ModuleTarget::Beacon))?;
            }
            Fix::RemoveBeacon | Fix::TurnOffBeacon => {
                self.change_recipe(id, |_, node, _| node.clear_beacon())?;
            }
            Fix::RemoveErrorAssemblerModules => {
                self.change_recipe(id, |data, node, _| {
                    node.remove_error_modules(data, ModuleTarget::Assembler);
                })?;
            }
            Fix::RemoveErrorBeaconModules => {
                self.change_recipe(id, |data, node, _| {
                    node.remove_error_modules(data, ModuleTarget::Beacon);
                })?;
            }
            Fix::RemoveFuelLinks => {
                if let Some(NodeKind::Recipe(recipe)) = self.graph.node(id).map(|n| n.kind())
                    && let Some(fuel) = recipe.fuel()
                {
                    let item = ItemQualityPair::new(fuel, self.data.default_quality());
                    for link in self.tab_links(id, crate::links::LinkType::Input, item) {
                        self.graph.delete_link(&self.data, link)?;
                    }
                }
            }
        }
        self.recalculate();
        Ok(())
    }

    /// Whether extra productivity applies to the recipe node's assembler.
    pub(super) fn extra_productivity_applies(&self, node: &RecipeNode) -> bool {
        self.data[node.assembler()].kind == EntityKind::Miner || self.graph.enable_extra_productivity_for_non_miners
    }
}
