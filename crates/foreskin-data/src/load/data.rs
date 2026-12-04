//! Mods, groups, qualities, items, fluids, plants and modules (`PresetDataLoader.cs`).

use serde_json::Value;

use super::baseline::{NORMAL_NAME, baseline_display_name};
use super::session::LIQUID_FUELS;
use super::{Loader, Result, ensure_new, invalid, json};
use crate::model::{
    DataObject, Group, Icon, Item, ItemId, Module, PlantProcess, Quality, QualityId, Rgb, Subgroup, SubgroupId,
};

impl Loader<'_> {
    /// Everything but entities and rocket launches, in the C# order.
    pub(super) fn load_data(&mut self, data: &Value) -> Result<()> {
        self.session.crafting_category_machines = super::build_crafting_category_machines(data);
        for node in json::array(data, "mods") {
            self.process_mod(node)?;
        }
        for node in json::array(data, "subgroups") {
            self.process_subgroup(node)?;
        }
        for node in json::array(data, "groups") {
            self.process_group(node)?;
        }
        for node in json::array(data, "qualities") {
            self.process_quality(node)?;
        }
        for quality in self.quality_ids() {
            self.process_quality_link(quality);
        }
        self.post_process_quality();
        for node in json::array(data, "fluids") {
            self.process_fluid(node)?;
        }
        for node in json::array(data, "items") {
            self.process_item(node)?;
        }
        let items: Vec<ItemId> = self.cache.items().values().copied().collect();
        for &item in &items {
            self.process_burn_item(item)?;
        }
        for node in json::array(data, "items") {
            self.process_plant_process(node)?;
        }
        for &item in &items {
            self.process_spoil_item(item)?;
        }
        for node in json::array(data, "modules") {
            self.process_module(node)?;
        }
        for node in json::array(data, "recipes") {
            self.process_recipe(node)?;
        }
        for node in json::array(data, "resources") {
            self.process_resource(node)?;
        }
        for node in json::array(data, "water_resources") {
            self.process_resource(node)?;
        }
        for node in json::array(data, "technologies") {
            self.process_technology(node)?;
        }
        for node in json::array(data, "technologies") {
            self.process_technology_prerequisites(node)?;
        }
        Ok(())
    }

    /// The preset icon of that name with its average color.
    pub(super) fn cached_icon(&self, name: &str) -> Option<(Icon, Rgb)> {
        let [_, r, g, b] = self.cache.icons.get(name)?.color;
        Some((Icon::Cached(name.to_string()), Rgb::new(r, g, b)))
    }

    /// The icon named by `icon_name`, else the one named by `icon_alt_name`.
    pub(super) fn node_icon(&self, node: &Value) -> Option<(Icon, Rgb)> {
        let named = |key| json::string(node, key).and_then(|name| self.cached_icon(&name));
        named("icon_name").or_else(|| named("icon_alt_name"))
    }

    pub(super) fn apply_node_icon(&self, object: &mut impl DataObject, node: &Value) {
        if let Some((icon, color)) = self.node_icon(node) {
            object.base_mut().set_icon_and_color(icon, color);
        }
    }

    /// The exported subgroup; the missing subgroup when the export names none (valid for e.g.
    /// cursor-only tools); `None` for a name the preset does not define.
    pub(super) fn resolve_subgroup(&self, node: &Value) -> Option<SubgroupId> {
        match json::string(node, "subgroup") {
            None => Some(self.cache.missing_subgroup()),
            Some(name) => self.cache.subgroups().get(&name).copied(),
        }
    }

    fn process_mod(&mut self, node: &Value) -> Result<()> {
        if let (Some(name), Some(version)) = (json::string(node, "name"), json::string(node, "version")) {
            ensure_new(self.cache.included_mods(), &name)?;
            self.cache.included_mods_mut().insert(name, version);
        }
        Ok(())
    }

    fn process_subgroup(&mut self, node: &Value) -> Result<()> {
        if let (Some(name), Some(order)) = (json::string(node, "name"), json::string(node, "order")) {
            ensure_new(self.cache.subgroups(), &name)?;
            self.cache.insert_subgroup(Subgroup::new(name, &order));
        }
        Ok(())
    }

    fn process_group(&mut self, node: &Value) -> Result<()> {
        let (Some(name), Some(localised_name), Some(order), Some(icon_name), Some(subgroups)) = (
            json::string(node, "name"),
            json::string(node, "localised_name"),
            json::string(node, "order"),
            json::string(node, "icon_name"),
            json::get(node, "subgroups"),
        ) else {
            return Ok(());
        };
        ensure_new(self.cache.groups(), &name)?;
        let mut group = Group::new(name.as_str(), localised_name, &order);
        if let Some((icon, color)) = self.cached_icon(&icon_name) {
            group.base.set_icon_and_color(icon, color);
        }
        let group = self.cache.add_group(group);
        for subgroup_name in json::elements(subgroups).filter_map(json::string_value) {
            let Some(&subgroup) = self.cache.subgroups().get(&subgroup_name) else {
                return Err(invalid(format!("unknown subgroup \"{subgroup_name}\"")));
            };
            self.cache[subgroup].group = Some(group);
            self.cache[group].subgroups.push(subgroup);
        }
        self.cache.groups_mut().insert(name, group);
        Ok(())
    }

    fn process_quality(&mut self, node: &Value) -> Result<()> {
        let (
            Some(name),
            Some(localised_name),
            Some(order),
            Some(icon_name),
            Some(hidden),
            Some(level),
            Some(beacon_power),
            Some(resource_drain),
        ) = (
            json::string(node, "name"),
            json::string(node, "localised_name"),
            json::string(node, "order"),
            json::string(node, "icon_name"),
            json::boolean(node, "hidden"),
            json::int(node, "level"),
            json::double(node, "beacon_power_multiplier"),
            json::double(node, "mining_drill_resource_drain_multiplier"),
        )
        else {
            return Ok(());
        };
        ensure_new(self.cache.qualities(), &name)?;
        let display_name = baseline_display_name(&name).map_or(localised_name, str::to_string);
        let mut quality = Quality::new(name, display_name, &order);
        if let Some((icon, color)) = self.cached_icon(&icon_name) {
            quality.base.set_icon_and_color(icon, color);
        }
        quality.available = !hidden;
        quality.set_enabled(!hidden);
        quality.level = level;
        quality.beacon_power_multiplier = beacon_power;
        quality.mining_drill_resource_drain_multiplier = resource_drain;
        quality.next_probability = json::double(node, "next_probability").unwrap_or(0.0);
        let next = json::string(node, "next").filter(|_| quality.next_probability != 0.0);
        let id = self.cache.insert_quality(quality);
        if let Some(next) = next {
            self.session.next_qualities.insert(id, next);
        }
        Ok(())
    }

    fn process_quality_link(&mut self, quality: QualityId) {
        let next = self.session.next_qualities.get(&quality);
        if let Some(&next) = next.and_then(|name| self.cache.qualities().get(name)) {
            self.cache[quality].next = Some(next);
            self.cache[next].prev = Some(quality);
        }
    }

    fn post_process_quality(&mut self) {
        self.ensure_baseline_qualities();

        // The default quality is always enabled and available.
        let normal = self.cache.qualities().get(NORMAL_NAME).copied();
        let default = normal.unwrap_or(self.cache.helpers().error_quality);
        self.cache.set_default_quality(default);
        self.cache[default].set_enabled(true);
        self.cache[default].available = true;

        // Along its chain, availability follows the enabled flag.
        let chain: Vec<QualityId> = self.cache.quality_chain(default).collect();
        if chain.last().is_some_and(|&last| self.cache[last].next.is_some()) {
            log::error!("Cyclic quality chain detected while applying default-quality availability.");
        }
        for quality in chain {
            self.cache[quality].available = self.cache[quality].enabled();
        }

        self.cache.update_quality_max_chain_length();
    }

    fn process_fluid(&mut self, node: &Value) -> Result<()> {
        let (
            Some(name),
            Some(localised_name),
            Some(order),
            Some(icon_name),
            Some(default_temperature),
            Some(heat_capacity),
            Some(gas_temperature),
            Some(max_temperature),
            Some(subgroup),
        ) = (
            json::string(node, "name"),
            json::string(node, "localised_name"),
            json::string(node, "order"),
            json::string(node, "icon_name"),
            json::double(node, "default_temperature"),
            json::double(node, "heat_capacity"),
            json::double(node, "gas_temperature"),
            json::double(node, "max_temperature"),
            self.resolve_subgroup(node),
        )
        else {
            return Ok(());
        };
        ensure_new(self.cache.items(), &name)?;
        let mut item = Item::new_fluid(name, localised_name, subgroup, &order);
        if let Some((icon, color)) = self.cached_icon(&icon_name) {
            item.base.set_icon_and_color(icon, color);
        }
        if let Some(fluid) = &mut item.fluid {
            fluid.default_temperature = default_temperature;
            fluid.specific_heat_capacity = heat_capacity;
            fluid.gas_temperature = gas_temperature;
            fluid.max_temperature = max_temperature;
        }
        let fuel_value = json::double(node, "fuel_value").filter(|&v| v > 0.0);
        if let Some(fuel_value) = fuel_value {
            item.fuel_value = fuel_value;
            item.pollution_multiplier = json::double(node, "emissions_multiplier").unwrap_or(1.0);
        }
        let id = self.cache.insert_item(item);
        if fuel_value.is_some() {
            let liquids = self
                .session
                .fuel_categories
                .entry(LIQUID_FUELS.to_string())
                .or_default();
            liquids.push(id);
        }
        Ok(())
    }

    pub(super) fn process_item(&mut self, node: &Value) -> Result<()> {
        // Some fluids (e.g. fluid-unknown) are listed as items too.
        let Some(name) = json::string(node, "name").filter(|n| !self.cache.items().contains_key(n)) else {
            return Ok(());
        };
        let (Some(localised_name), Some(order), Some(stack_size), Some(weight), Some(coefficient), Some(subgroup)) = (
            json::string(node, "localised_name"),
            json::string(node, "order"),
            json::int(node, "stack_size"),
            json::double(node, "weight"),
            json::double(node, "ingredient_to_weight_coefficient"),
            self.resolve_subgroup(node),
        ) else {
            return Ok(());
        };
        let mut item = Item::new(name, localised_name, subgroup, &order);
        self.apply_node_icon(&mut item, node);
        item.stack_size = stack_size;
        item.weight = weight;
        item.ingredient_to_weight_coefficient = coefficient;

        // Factorio drops fuels without a fuel value.
        let mut category = None;
        if let (Some(fuel_category), Some(fuel_value)) =
            (json::string(node, "fuel_category"), json::double(node, "fuel_value"))
            && fuel_value > 0.0
        {
            item.fuel_value = fuel_value;
            item.pollution_multiplier = json::double(node, "fuel_emissions_multiplier").unwrap_or(1.0);
            category = Some(fuel_category);
        }

        let mut spoil_result = None;
        if let (Some(result), Some(times)) = (json::string(node, "spoil_result"), json::get(node, "q_spoil_time")) {
            for (quality, seconds) in self.quality_values(json::elements(times))? {
                if item.spoilage_times.insert(quality, seconds).is_some() {
                    return Err(invalid("duplicate quality in q_spoil_time"));
                }
            }
            spoil_result = Some(result);
        }

        let id = self.cache.insert_item(item);
        if let Some(category) = category {
            self.session.fuel_categories.entry(category).or_default().push(id);
        }
        if let Some(result) = json::string(node, "burnt_result") {
            self.session.burn_results.insert(id, result);
        }
        if let Some(result) = spoil_result {
            self.session.spoil_results.insert(id, result);
        }
        Ok(())
    }

    /// `[{"quality": .., "value": ..}]` entries; incomplete ones are skipped.
    pub(super) fn quality_values<'v>(&self, entries: impl Iterator<Item = &'v Value>) -> Result<Vec<(QualityId, f64)>> {
        entries
            .filter_map(|entry| Some((json::string(entry, "quality")?, json::double(entry, "value")?)))
            .map(|(name, value)| Ok((self.quality(&name)?, value)))
            .collect()
    }

    fn process_burn_item(&mut self, item: ItemId) -> Result<()> {
        if let Some(name) = self.session.burn_results.get(&item) {
            let result = self.item(name)?;
            self.cache[item].burn_result = Some(result);
            self.cache[result].fuel_origin = Some(item);
        }
        Ok(())
    }

    fn process_plant_process(&mut self, node: &Value) -> Result<()> {
        let (Some(results), Some(name), Some(grow_time)) = (
            json::get(node, "plant_results"),
            json::string(node, "name"),
            json::double(node, "plant_growth_time"),
        ) else {
            return Ok(());
        };
        let seed = self.item(&name)?;
        let seed_name = self.cache[seed].name().to_string();
        ensure_new(self.cache.plant_processes(), &seed_name)?;
        let mut process = PlantProcess::new(seed_name);
        process.seed = Some(seed);
        process.grow_time = grow_time;

        let mut products = Vec::new();
        for product in json::elements(results) {
            let Some(product_name) = json::string(product, "name") else {
                continue;
            };
            let item = self.item(&product_name)?;
            let amount = json::double(product, "amount").unwrap_or(0.0);
            if amount != 0.0 {
                process.add_product(item, amount);
                products.push(item);
            }
        }
        let id = self.cache.insert_plant_process(process);
        for item in products {
            self.cache[item].plant_origins.insert(seed);
            self.cache[seed].plant_result = Some(id);
        }
        Ok(())
    }

    fn process_spoil_item(&mut self, item: ItemId) -> Result<()> {
        if let Some(name) = self.session.spoil_results.get(&item) {
            let result = self.item(name)?;
            self.cache[item].spoil_result = Some(result);
            self.cache[result].spoil_origins.insert(item);
        }
        Ok(())
    }

    fn process_module(&mut self, node: &Value) -> Result<()> {
        let (Some(name), Some(localised_name), Some(tier), Some(category)) = (
            json::string(node, "name"),
            json::string(node, "localised_name"),
            json::int(node, "tier"),
            json::string(node, "category"),
        ) else {
            return Ok(());
        };
        ensure_new(self.cache.modules(), &name)?;
        let mut module = Module::new(name, localised_name);
        self.apply_node_icon(&mut module, node);
        // Three decimals, halves away from zero.
        let effect = |key| (json::nested_double(node, "module_effects", key).unwrap_or(0.0) * 1000.0).round() / 1000.0;
        module.speed = effect("speed");
        module.productivity = effect("productivity");
        module.consumption = effect("consumption");
        module.pollution = effect("pollution");
        module.quality = effect("quality");
        module.tier = tier;
        module.category = category.clone();
        let id = self.cache.insert_module(module);
        self.session.module_categories.entry(category).or_default().push(id);
        Ok(())
    }
}
