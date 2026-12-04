//! Machines and beacons: common properties, fuels and crafting links
//! (`EntityDataLoader.cs`).

use serde_json::Value;

use super::recipes::AllowedEffects;
use super::session::{LIQUID_FUELS, WATER_TILE_CATEGORY};
use super::{Loader, Result, ensure_new, invalid, json};
use crate::model::{DataObject, EnergySource, Entity, EntityId, EntityKind, FRange, ItemId, QualityId, RecipeId};

fn energy_source(node: &Value) -> EnergySource {
    match json::string(node, "fuel_type").as_deref() {
        Some("item") => EnergySource::Burner,
        Some("fluid") => EnergySource::FluidBurner,
        Some("electricity") => EnergySource::Electric,
        Some("heat") => EnergySource::Heat,
        _ => EnergySource::Void,
    }
}

fn entity_kind(entity_type: Option<&str>) -> EntityKind {
    match entity_type {
        Some("beacon") => EntityKind::Beacon,
        Some("mining-drill") => EntityKind::Miner,
        Some("offshore-pump") => EntityKind::OffshorePump,
        Some("furnace" | "assembling-machine" | "rocket-silo") => EntityKind::Assembler,
        Some("boiler") => EntityKind::Boiler,
        Some("generator") => EntityKind::Generator,
        Some("burner-generator") => EntityKind::BurnerGenerator,
        Some("reactor") => EntityKind::Reactor,
        _ => EntityKind::Error,
    }
}

impl Loader<'_> {
    pub(super) fn load_entities(&mut self, data: &Value) -> Result<()> {
        for node in json::array(data, "entities") {
            self.process_entity(node)?;
        }
        Ok(())
    }

    /// The `character` entity only lends its crafting abilities to the player assembler.
    pub(super) fn load_character(&mut self, node: Option<&Value>) {
        let Some(node) = node else {
            return;
        };
        let player = self.cache.player_assembler();
        self.link_crafting(node, player);
        let name = self.cache[player].name().to_string();
        self.cache.assemblers_mut().insert(name, player);
    }

    fn process_entity(&mut self, node: &Value) -> Result<()> {
        let entity_type = json::string(node, "type");
        if entity_type.as_deref() == Some("character") {
            return Ok(());
        }
        let (Some(name), Some(localised_name)) = (json::string(node, "name"), json::string(node, "localised_name"))
        else {
            return Ok(());
        };
        let source = energy_source(node);
        let kind = entity_kind(entity_type.as_deref());
        if kind == EntityKind::Error {
            log::error!("Unexpected type of entity ({entity_type:?}) in json data!");
        }
        let mut entity = if kind == EntityKind::Beacon {
            Entity::new_beacon(name.as_str(), localised_name, source)
        } else {
            Entity::new(name.as_str(), localised_name, kind, source)
        };
        self.apply_node_icon(&mut entity, node);
        for item in json::strings(node, "items_to_place_this") {
            if let Some(&item) = self.cache.items().get(&item) {
                entity.associated_items.push(item);
            }
        }

        if let Some(speeds) = json::get(node, "q_speed") {
            for (quality, speed) in self.quality_values(json::elements(speeds))? {
                entity.speeds.insert(quality, speed);
            }
        } else if let Some(speed) = json::double(node, "speed") {
            for quality in self.quality_ids() {
                entity.speeds.insert(quality, speed);
            }
        }
        entity.module_slots = json::int(node, "module_inventory_size").unwrap_or(0);

        let takes_modules = matches!(
            kind,
            EntityKind::Assembler | EntityKind::Miner | EntityKind::Rocket | EntityKind::Beacon
        );
        if takes_modules && let Some(data) = entity.assembler_mut() {
            let effect = |key| json::nested_double(node, "base_module_effects", key).unwrap_or(0.0);
            data.base_consumption_bonus = effect("consumption");
            data.base_speed_bonus = effect("speed");
            data.base_productivity_bonus = effect("productivity");
            data.base_pollution_bonus = effect("pollution");
            data.base_quality_bonus = effect("quality");
            data.allow_modules = json::boolean(node, "uses_module_effects") == Some(true);
            data.allow_beacons = json::boolean(node, "uses_beacon_effects") == Some(true);
        }

        let id = self.cache.add_entity(entity);
        if takes_modules && let Some(effects) = AllowedEffects::read(node) {
            self.link_entity_modules(id, node, effects);
        }
        self.process_energy(node, id)?;

        let registered = match kind {
            EntityKind::Beacon => {
                self.process_beacon(node, id);
                true
            }
            EntityKind::Assembler => {
                self.link_crafting(node, id);
                true
            }
            EntityKind::Boiler => self.process_boiler(node, id)?,
            EntityKind::BurnerGenerator => {
                self.process_burner_generator(id);
                true
            }
            EntityKind::Generator => self.process_generator(node, id)?,
            EntityKind::Miner => {
                self.process_miner(node, id);
                true
            }
            EntityKind::OffshorePump => {
                let water = self.session.resource_categories.get(WATER_TILE_CATEGORY).cloned();
                self.process_offshore_pump(node, id, &water.unwrap_or_default())?
            }
            EntityKind::Reactor => {
                self.process_reactor(node, id);
                true
            }
            EntityKind::Rocket | EntityKind::Error => false,
        };
        if registered {
            if kind == EntityKind::Beacon {
                ensure_new(self.cache.beacons(), &name)?;
                self.cache.beacons_mut().insert(name, id);
            } else {
                ensure_new(self.cache.assemblers(), &name)?;
                self.cache.assemblers_mut().insert(name, id);
            }
        }
        Ok(())
    }

    fn link_entity_modules(&mut self, entity: EntityId, node: &Value, effects: AllowedEffects) {
        let is_beacon = self.cache[entity].beacon().is_some();
        for module in self.modules_in_allowed_categories(node) {
            if !effects.permits(&self.cache[module]) {
                continue;
            }
            self.cache[entity].modules.insert(module);
            if is_beacon {
                self.cache[module].beacons.insert(entity);
            } else {
                self.cache[module].assemblers.insert(entity);
            }
        }
    }

    fn add_fuel(&mut self, entity: EntityId, fuel: ItemId) {
        self.cache[entity].fuels.insert(fuel);
        self.cache[fuel].fuels_entities.insert(entity);
    }

    fn per_quality(&self, node: &Value, key: &str) -> Result<Vec<(QualityId, f64)>> {
        self.quality_values(json::array(node, key))
    }

    /// Pollution, energy use and output, and the fuels the entity accepts.
    fn process_energy(&mut self, node: &Value, id: EntityId) -> Result<()> {
        let productions = self.per_quality(node, "q_energy_production")?;
        let consumptions = self.per_quality(node, "q_max_energy_usage")?;
        let entity = &mut self.cache[id];
        entity.consumption_effectivity = json::double(node, "fuel_effectivity").unwrap_or(0.0);
        if let Some(pollution) = json::get(node, "pollution").and_then(Value::as_object) {
            let amounts = pollution
                .iter()
                .filter_map(|(name, amount)| Some((name.clone(), amount.as_f64()?)));
            entity.pollution.extend(amounts);
        }
        entity.energy_productions.extend(productions);
        entity.energy_drain = json::double(node, "drain").unwrap_or(0.0);
        entity.energy_consumptions.extend(consumptions);

        let source = entity.energy_source;
        match source {
            EnergySource::Burner => {
                for category in json::strings(node, "fuel_categories") {
                    let fuels = self.session.fuel_categories.get(&category).cloned();
                    for fuel in fuels.unwrap_or_default() {
                        self.add_fuel(id, fuel);
                    }
                }
            }
            EnergySource::FluidBurner => {
                let by_temperature = json::boolean(node, "burns_fluid") != Some(true);
                entity.is_temperature_fluid_burner = by_temperature;
                entity.fluid_fuel_temperature_range = FRange::new(
                    json::double(node, "minimum_fuel_temperature").unwrap_or(f64::NEG_INFINITY),
                    json::double(node, "maximum_fuel_temperature").unwrap_or(f64::INFINITY),
                );
                let liquids = self.session.fuel_categories.get(LIQUID_FUELS).cloned();
                let liquids = liquids.unwrap_or_default();
                let fuels = match json::string(node, "fuel_filter") {
                    Some(filter) => {
                        let fuel = self.item(&filter)?;
                        // A filter naming a fluid that does not burn leaves the entity without fuel.
                        if by_temperature || liquids.contains(&fuel) {
                            vec![fuel]
                        } else {
                            Vec::new()
                        }
                    }
                    None if !by_temperature => liquids,
                    // Any fluid, burnt by its temperature.
                    None => {
                        let items = self.cache.items().values().copied();
                        items.filter(|&item| self.cache[item].is_fluid()).collect()
                    }
                };
                for fuel in fuels {
                    self.add_fuel(id, fuel);
                }
            }
            EnergySource::Heat => {
                let heat = self.cache.helpers().heat_item;
                self.add_fuel(id, heat);
            }
            EnergySource::Electric | EnergySource::Void => {}
        }
        Ok(())
    }

    fn process_beacon(&mut self, node: &Value, id: EntityId) {
        let Some(beacon) = self.cache[id].beacon_mut() else {
            return;
        };
        beacon.distribution_effectivity = json::double(node, "distribution_effectivity").unwrap_or(0.5);
        beacon.distribution_effectivity_quality_boost =
            json::double(node, "distribution_effectivity_bonus_per_quality_level").unwrap_or(0.0);
        if json::get(node, "profile").is_none() {
            return;
        }
        let mut last = 0.5;
        let mut values = json::array(node, "profile").map(|v| v.as_f64().unwrap_or(0.0));
        for slot in beacon.profile.iter_mut().skip(1) {
            last = values.next().unwrap_or(last);
            *slot = last;
        }
        // Used for fewer than one beacon.
        beacon.profile[0] = beacon.profile[1];
    }

    /// Recipes listed by name and by crafting category.
    fn link_crafting(&mut self, node: &Value, assembler: EntityId) {
        for recipe in json::strings(node, "craftable_recipes") {
            if let Some(&recipe) = self.cache.recipes().get(&recipe) {
                self.cache.link_recipe_assembler(recipe, assembler);
            }
        }
        for category in json::strings(node, "crafting_categories") {
            let recipes = self.session.crafting_categories.get(&category).cloned();
            for recipe in recipes.unwrap_or_default() {
                self.cache.link_recipe_assembler(recipe, assembler);
            }
        }
    }

    /// Recipes without any machine so far get those the export lists for their categories.
    pub(super) fn link_recipes_to_crafting_category_machines(&mut self) {
        let recipes: Vec<RecipeId> = self.cache.recipes().values().copied().collect();
        for recipe in recipes {
            if !self.cache[recipe].assemblers.is_empty() {
                continue;
            }
            let categories = self.cache[recipe].crafting_category_keys.clone();
            for category in &categories {
                let Some(names) = self.session.crafting_category_machines.get(category) else {
                    continue;
                };
                for name in names {
                    if let Some(&assembler) = self.cache.assemblers().get(name) {
                        self.cache.link_recipe_assembler(recipe, assembler);
                    }
                }
            }
        }
    }

    pub(super) fn require_fluid(&self, name: &str) -> Result<ItemId> {
        let item = self.item(name)?;
        if self.cache[item].is_fluid() {
            Ok(item)
        } else {
            Err(invalid(format!("item \"{name}\" is not a fluid")))
        }
    }
}
