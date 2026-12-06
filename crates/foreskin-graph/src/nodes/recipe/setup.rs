//! Changing a recipe node's assembler, fuel and beacon so that what depends on them stays
//! valid, and choosing defaults (`RecipeNodeController.SetAssembler`, `AutoSetAssembler`,
//! `SetFuel`, `AutoSetFuel`, `SetBeacon`, `ClearBeacon`, `AutoSetAssemblerModules`).
//!
//! These only change the node. Use them through
//! [`Graph::edit_recipe`](crate::graph::Graph::edit_recipe) so that inputs, outputs and links
//! follow.

use foreskin_data::model::{DataCache, DataObject, ItemId};

use super::RecipeNode;
use crate::quality::{AssemblerQualityPair, BeaconQualityPair, ModuleQualityPair};
use crate::selectors::{AssemblerStyle, FuelSelector, ModuleStyle, select_assembler, select_modules};

impl RecipeNode {
    /// Uses `assembler`, then fixes up what no longer fits it: the fuel (kept if the assembler
    /// burns it, else the default one, none for electric assemblers), modules the assembler
    /// or recipe do not take, modules beyond its slots, and the beacon (dropped if no module
    /// can work).
    pub fn change_assembler(&mut self, data: &DataCache, assembler: AssemblerQualityPair, fuels: &mut FuelSelector) {
        self.set_assembler(assembler);
        let entity = &data[assembler.assembler];

        if !entity.is_burner() {
            self.change_fuel(data, None, fuels);
        } else if self.fuel().is_some_and(|fuel| entity.fuels.contains(fuel)) {
            self.change_fuel(data, self.fuel(), fuels);
        } else {
            self.auto_set_fuel(data, fuels);
        }

        let recipe = &data[self.recipe().recipe];
        self.assembler_modules_mut().retain(|m| {
            !data[m.module].is_missing
                && entity.modules.contains(m.module)
                && recipe.assembler_modules.contains(m.module)
                && data[m.quality].available
                && !data[m.quality].is_missing
        });
        let slots = usize::try_from(entity.module_slots).unwrap_or(0);
        self.assembler_modules_mut().truncate(slots);

        if entity.modules.is_empty() || recipe.assembler_modules.is_empty() {
            self.clear_beacon();
        } else {
            self.choose_beacon(data, self.beacon());
        }
    }

    /// The default assembler of the recipe in the given style, at the current quality (the
    /// default one if that is missing or disabled), with its default fuel. A recipe without
    /// assemblers keeps its assembler.
    pub fn auto_set_assembler(&mut self, data: &DataCache, style: AssemblerStyle, fuels: &mut FuelSelector) {
        let current = self.selected_assembler();
        let quality = if data[current.quality].is_missing || !data[current.quality].enabled() {
            data.default_quality()
        } else {
            current.quality
        };
        if let Some(assembler) = select_assembler(data, self.recipe().recipe, style) {
            self.change_assembler(data, AssemblerQualityPair::new(assembler, quality), fuels);
        }
        self.auto_set_fuel(data, fuels);
    }

    /// Uses `fuel` (and remembers it as the latest used) if it, or the burn result that goes
    /// with it, differs from the current. Note that the burnt item set by hand is only
    /// forgotten when the fuel itself changes.
    pub fn change_fuel(&mut self, data: &DataCache, fuel: Option<ItemId>, fuels: &mut FuelSelector) {
        let current = self.fuel();
        let remains = self.fuel_remains(data);
        let differs = current != fuel
            || (current.is_none() && remains.is_some())
            || current.is_some_and(|c| data[c].burn_result != remains);
        if differs {
            self.set_fuel(fuel);
            fuels.use_fuel(fuel);
        }
    }

    /// The default fuel of the selected assembler.
    pub fn auto_set_fuel(&mut self, data: &DataCache, fuels: &mut FuelSelector) {
        let fuel = fuels.get_fuel(data, Some(self.assembler()));
        self.change_fuel(data, fuel, fuels);
    }

    pub fn clear_beacon(&mut self) {
        self.set_beacon(None);
        self.beacon_modules_mut().clear();
        self.set_beacon_count(0.0);
        self.set_beacons_per_assembler(0.0);
        self.set_beacons_const(0.0);
    }

    /// Uses `beacon`, dropping its modules that do not fit, and any beyond its slots. Without
    /// a beacon, or one that is not a beacon, this clears the beacon.
    pub fn choose_beacon(&mut self, data: &DataCache, beacon: Option<BeaconQualityPair>) {
        let Some(beacon) = beacon.filter(|b| data[b.beacon].beacon().is_some()) else {
            self.clear_beacon();
            return;
        };
        self.set_beacon(Some(beacon));
        let entity = &data[beacon.beacon];
        let assembler = &data[self.assembler()];
        let recipe = &data[self.recipe().recipe];
        self.beacon_modules_mut().retain(|m| {
            !data[m.module].is_missing
                && assembler.modules.contains(m.module)
                && recipe.assembler_modules.contains(m.module)
                && entity.modules.contains(m.module)
                && data[m.quality].available
                && !data[m.quality].is_missing
        });
        let slots = usize::try_from(entity.module_slots).unwrap_or(0);
        self.beacon_modules_mut().truncate(slots);
    }

    /// Replaces the assembler modules with the style's choice at the default quality.
    pub fn auto_set_assembler_modules(&mut self, data: &DataCache, style: ModuleStyle) {
        let quality = data.default_quality();
        let chosen = select_modules(data, self.assembler(), self.recipe().recipe, style);
        let modules = self.assembler_modules_mut();
        modules.clear();
        modules.extend(chosen.into_iter().map(|m| ModuleQualityPair::new(m, quality)));
    }
}
