//! Formulas of the recipe node against values worked out by hand from `RecipeNode.cs`, and
//! the value part of `BeaconElementDrawTests.cs` (a beacon holding more than six modules).

use foreskin_data::model::{
    DataObject, EnergySource, Entity, EntityId, EntityKind, Item, Module, ModuleId, Quality, QualityId, RecipeId,
};

use super::*;
use crate::graph::{Graph, RateUnit};
use crate::nodes::{NodeId, NodeKind, NodeState, Point};
use crate::quality::{AssemblerQualityPair, BeaconQualityPair, ItemQualityPair, ModuleQualityPair, RecipeQualityPair};
use crate::test_util::TestContext;

pub(super) fn assert_close(actual: f64, expected: f64) {
    let tolerance = 1e-9 * expected.abs().max(1.0);
    assert!((actual - expected).abs() <= tolerance, "{actual} is not {expected}");
}

pub(super) fn recipe_node(graph: &Graph, id: NodeId) -> &RecipeNode {
    match graph[id].kind() {
        NodeKind::Recipe(node) => node,
        other => panic!("not a recipe node: {other:?}"),
    }
}

/// Recipe `make-plate`: 2 iron to 3 plate (all 3 take productivity) in 2 seconds. Assembler
/// `asm`: speed 2, 2 module slots, 150 kW with 5 kW drain. Beacon `beacon`: 2 slots,
/// effectivity 1.5 (8 beacons count 0.75 each), 480 kW. Modules: `prod-1` (-5% speed, +4%
/// productivity, +40% energy, +10% pollution) and `speed-1` (+20% speed, +50% energy), both
/// usable in the assembler, the recipe and the beacon.
pub(super) struct Fixture {
    pub ctx: TestContext,
    pub graph: Graph,
    pub recipe: RecipeId,
    pub assembler: EntityId,
    pub beacon: EntityId,
    pub prod: ModuleId,
    pub speed: ModuleId,
    pub iron: ItemQualityPair,
    pub plate: ItemQualityPair,
}

pub(super) fn fixture() -> Fixture {
    let mut ctx = TestContext::new();
    let quality = ctx.quality;
    let (iron, plate) = (ctx.item("iron"), ctx.item("plate"));
    let recipe = ctx.recipe("make-plate");
    ctx.data[recipe].time = 2.0;
    ctx.data
        .recipe_add_ingredient(recipe, iron.item, 2.0, f64::NAN, f64::NAN);
    ctx.data.recipe_add_product(recipe, plate.item, 3.0, 3.0, f64::NAN);

    let mut assembler = Entity::new("asm", "asm", EntityKind::Assembler, EnergySource::Electric);
    assembler.speeds.insert(quality, 2.0);
    assembler.energy_consumptions.insert(quality, 150_000.0);
    assembler.energy_drain = 5_000.0;
    assembler.module_slots = 2;
    assembler.available_override = true;
    let assembler = ctx.data.insert_entity(assembler);
    ctx.data.link_recipe_assembler(recipe, assembler);

    let mut beacon = Entity::new_beacon("beacon", "beacon", EnergySource::Electric);
    beacon.module_slots = 2;
    beacon.energy_productions.insert(quality, 480_000.0);
    beacon.available_override = true;
    if let Some(data) = beacon.beacon_mut() {
        data.distribution_effectivity = 1.5;
    }
    let beacon = ctx.data.insert_entity(beacon);

    let mut modules = Vec::new();
    for (name, speed, productivity, consumption, pollution) in
        [("prod-1", -0.05, 0.04, 0.4, 0.1), ("speed-1", 0.2, 0.0, 0.5, 0.0)]
    {
        // A module is available when the item of its name is.
        ctx.item(name);
        let mut module = Module::new(name, name);
        module.speed = speed;
        module.productivity = productivity;
        module.consumption = consumption;
        module.pollution = pollution;
        let module = ctx.data.insert_module(module);
        ctx.data[assembler].modules.insert(module);
        ctx.data[beacon].modules.insert(module);
        ctx.data[recipe].assembler_modules.insert(module);
        ctx.data[recipe].beacon_modules.insert(module);
        modules.push(module);
    }

    let graph = ctx.graph();
    Fixture {
        ctx,
        graph,
        recipe,
        assembler,
        beacon,
        prod: modules[0],
        speed: modules[1],
        iron,
        plate,
    }
}

impl Fixture {
    pub fn quality(&self) -> QualityId {
        self.ctx.quality
    }

    /// A bare node of the recipe made in `assembler` at the default quality.
    pub fn node_in(&mut self, assembler: EntityId) -> NodeId {
        let recipe = RecipeQualityPair::new(self.recipe, self.quality());
        let assembler = AssemblerQualityPair::new(assembler, self.quality());
        self.graph
            .create_recipe_node_with(&self.ctx.data, recipe, assembler, Point::default())
    }

    pub fn node(&mut self) -> NodeId {
        self.node_in(self.assembler)
    }

    pub fn edit<R>(&mut self, id: NodeId, change: impl FnOnce(&mut RecipeNode) -> R) -> R {
        self.graph.edit_recipe(&self.ctx.data, id, change).unwrap()
    }

    pub fn recipe_node(&self, id: NodeId) -> &RecipeNode {
        recipe_node(&self.graph, id)
    }
}

fn pair(module: ModuleId, quality: QualityId) -> ModuleQualityPair {
    ModuleQualityPair::new(module, quality)
}

#[test]
fn bare_node_has_recipe_amounts_and_no_effects() {
    let mut f = fixture();
    let id = f.node();
    let (data, node) = (&f.ctx.data, f.recipe_node(id));

    assert_eq!(node.inputs(), [f.iron]);
    assert_eq!(node.outputs(), [f.plate]);
    assert_close(node.input_rate_for(f.iron).unwrap(), 2.0);
    assert_close(node.output_rate_for(f.plate).unwrap(), 3.0);
    assert_eq!(node.input_rate_for(f.plate), None);
    assert_close(node.speed_multiplier(data, 1.0), 1.0);
    assert_close(node.productivity_bonus(data), 0.0);
    assert_close(node.consumption_multiplier(data), 1.0);
    assert_close(node.quality_multiplier(data), 0.0);
    // 2 s recipe at speed 2.
    assert_close(node.factory_rate(data, 1.0), 1.0);
    assert_close(node.assembler_energy_consumption(data), 155_000.0);
    assert_eq!(node.total_beacons(1.0), 0);
    assert_eq!(f.graph[id].state(), NodeState::MissingLink);
}

#[test]
fn two_productivity_modules_and_eight_speed_beacons() {
    let mut f = fixture();
    let id = f.node();
    let (q, prod, speed, beacon) = (f.quality(), f.prod, f.speed, f.beacon);
    f.edit(id, |n| {
        n.assembler_modules_mut().extend([pair(prod, q); 2]);
        n.set_beacon(Some(BeaconQualityPair::new(beacon, q)));
        n.set_beacon_count(8.0);
        n.beacon_modules_mut().extend([pair(speed, q); 2]);
        n.set_beacons_per_assembler(8.0);
    });
    let (data, node) = (&f.ctx.data, f.recipe_node(id));

    // Eight beacons of effectivity 0.5 * 1.5 transmit 8 * 0.75 = 6 times their modules.
    // speed: 1 + 2 * -0.05 + 2 * 0.2 * 6; consumption: 1 + 2 * 0.4 + 2 * 0.5 * 6.
    assert_close(node.speed_multiplier(data, 1.0), 3.3);
    assert_close(node.productivity_bonus(data), 0.08);
    assert_close(node.consumption_multiplier(data), 7.8);
    assert_close(node.pollution_multiplier(data), 1.2);
    assert_close(node.quality_multiplier(data), 0.0);

    assert_close(node.assembler_speed(data, 1.0), 6.6);
    assert_close(node.factory_rate(data, 1.0), 2.0 / 6.6);
    // 3 + 3 * 0.08 plates; ingredients do not change.
    assert_close(node.output_rate_for(f.plate).unwrap(), 3.24);
    assert_close(node.input_rate_for(f.iron).unwrap(), 2.0);
    assert_close(node.min_output_ratio(), 3.24);
    // One assembler: 5 kW drain + 150 kW * 7.8, one beacon 480 kW.
    assert_close(node.assembler_energy_consumption(data), 1_175_000.0);
    assert_close(node.beacon_energy_consumption(data), 480_000.0);
    assert_close(node.total_crafts(data, 1.0), 3.3);

    // A solved rate of 1 plate batch per second needs 2 / 6.6 assemblers.
    f.graph.set_solved_rate(id, 1.0);
    let totals = f.graph.recipe_totals(data, id).unwrap();
    let assemblers = 2.0 / 6.6;
    assert_close(totals.assemblers, assemblers);
    assert_close(totals.crafts, 3.3);
    assert_close(
        totals.assembler_electrical_consumption,
        5_000.0 + assemblers * 150_000.0 * 7.8,
    );
    assert_eq!(totals.beacons, 8);
    assert_close(totals.beacon_electrical_consumption, 8.0 * 480_000.0);
    assert_close(totals.fuel_consumption, 0.0);
    assert_close(totals.generator_electrical_production, 0.0);
}

#[test]
fn beacon_and_module_quality_scale_the_bonuses() {
    let mut f = fixture();
    let normal = f.quality();
    let mut rare = Quality::new("rare", "Rare", "c");
    rare.level = 2;
    let rare = f.ctx.data.insert_quality(rare);
    if let Some(data) = f.ctx.data[f.beacon].beacon_mut() {
        data.distribution_effectivity_quality_boost = 0.2;
    }
    let id = f.node();
    let (speed, beacon) = (f.speed, f.beacon);
    f.edit(id, |n| {
        n.set_beacon(Some(BeaconQualityPair::new(beacon, rare)));
        n.set_beacon_count(8.0);
        n.beacon_modules_mut().extend([pair(speed, rare); 2]);
        n.assembler_modules_mut().push(pair(speed, normal));
    });
    let (data, node) = (&f.ctx.data, f.recipe_node(id));

    // Effectivity 0.5 * (1.5 + 2 * 0.2) = 0.95, transmission 7.6; a level 2 speed module
    // gives 0.2 * 1.6 = 0.32.
    assert_close(node.speed_multiplier(data, 1.0), 1.0 + 0.2 + 2.0 * 0.32 * 7.6);
    // The consumption penalty of the module does not grow with quality.
    assert_close(node.consumption_multiplier(data), 1.0 + 0.5 + 2.0 * 0.5 * 7.6);
}

#[test]
fn multipliers_have_floors_and_productivity_a_cap() {
    let mut f = fixture();
    let q = f.quality();
    let mut dud = Module::new("dud", "dud");
    dud.speed = -0.9;
    dud.consumption = -0.9;
    dud.pollution = -0.9;
    dud.quality = -0.5;
    let dud = f.ctx.data.insert_module(dud);
    let id = f.node();
    f.edit(id, |n| n.assembler_modules_mut().extend([pair(dud, q); 2]));
    let (data, node) = (&f.ctx.data, f.recipe_node(id));

    // C# floors at the float 0.2f.
    let floor = f64::from(0.2_f32);
    assert_close(node.speed_multiplier(data, 1.0), floor);
    assert_close(node.consumption_multiplier(data), floor);
    assert_close(node.pollution_multiplier(data), floor);
    assert_close(node.quality_multiplier(data), 0.0);

    f.edit(id, |n| n.set_extra_productivity_bonus(-1.0));
    assert_close(f.recipe_node(id).productivity_bonus(&f.ctx.data), 0.0);
    f.edit(id, |n| n.set_extra_productivity_bonus(5.0));
    assert_close(f.recipe_node(id).productivity_bonus(&f.ctx.data), 5.0);
    let recipe = f.recipe;
    f.ctx.data[recipe].max_productivity_bonus = 3.0;
    f.edit(id, |_| ());
    assert_close(f.recipe_node(id).productivity_bonus(&f.ctx.data), 3.0);
    // 3 + 3 * 3
    assert_close(f.recipe_node(id).output_rate_for(f.plate).unwrap(), 12.0);
}

#[test]
fn assembler_base_productivity_counts() {
    let mut f = fixture();
    let assembler = f.assembler;
    if let Some(data) = f.ctx.data[assembler].assembler_mut() {
        data.base_productivity_bonus = 0.5;
    }
    let id = f.node();
    f.edit(id, |n| n.set_extra_productivity_bonus(0.25));
    assert_close(f.recipe_node(id).productivity_bonus(&f.ctx.data), 0.75);
    // 3 + 3 * 0.75
    assert_close(f.recipe_node(id).output_rate_for(f.plate).unwrap(), 5.25);
}

#[test]
fn a_rocket_silo_counts_rockets_per_rate_unit() {
    let mut f = fixture();
    let silo = Entity::new("silo", "silo", EntityKind::Rocket, EnergySource::Electric);
    let silo = f.ctx.data.insert_entity(silo);
    let id = f.node_in(silo);
    f.graph.rate_unit = RateUnit::Per1Min;
    let rate_multiplier = f.graph.rate_unit.multiplier();

    let node = f.recipe_node(id);
    assert_close(node.speed_multiplier(&f.ctx.data, rate_multiplier), 1.0 / 60.0);
    // One craft per second is 60 per minute; the recipe takes 2 s.
    f.graph.set_solved_rate(id, 1.0);
    assert_close(f.graph.actual_set_value(&f.ctx.data, id), 120.0);
    f.graph.set_desired_set_value(&f.ctx.data, id, 120.0);
    assert_close(f.graph.desired_rate_per_sec(&f.ctx.data, id), 1.0);
}

#[test]
fn a_per_silo_rocket_assembler_counts_launches_per_rate_unit() {
    // The synthetic assembler of a silo with another part item (e.g. a space probe silo) is a
    // `Rocket` like the shared one, whatever its name, so the same speed rule applies. (The
    // loader test checks that the loaded probe assembler has that kind.) Launch recipes have
    // a placeholder time of 1 s, so that is used here.
    let mut f = fixture();
    let recipe = f.recipe;
    f.ctx.data[recipe].time = 1.0;
    let silo = Entity::new(
        "§§a:rocket-assembler:se-space-probe-rocket-silo",
        "Rocket (Space probe rocket silo)",
        EntityKind::Rocket,
        EnergySource::Void,
    );
    let silo = f.ctx.data.insert_entity(silo);
    let id = f.node_in(silo);
    f.graph.rate_unit = RateUnit::Per1Min;
    let rate_multiplier = f.graph.rate_unit.multiplier();

    assert_close(
        f.recipe_node(id).speed_multiplier(&f.ctx.data, rate_multiplier),
        1.0 / 60.0,
    );
    // A solved rate of 1 launch per second is 60 launches per minute, which is the count shown.
    f.graph.set_solved_rate(id, 1.0);
    assert_close(f.graph.actual_set_value(&f.ctx.data, id), 60.0);
}

#[test]
fn set_values_follow_assembler_speed() {
    let mut f = fixture();
    let id = f.node();
    assert_eq!(f.graph.set_value_description(id), "# of Assemblers:");
    assert_eq!(f.graph.max_desired_set_value(id), 1e6);

    // 4 assemblers of speed 2 on a 2 s recipe: 4 crafts per second.
    f.graph.set_desired_set_value(&f.ctx.data, id, 4.0);
    assert_close(f.graph.desired_rate_per_sec(&f.ctx.data, id), 4.0);
    assert_close(f.graph.desired_set_value(&f.ctx.data, id), 4.0);
    f.graph.set_solved_rate(id, 3.0);
    assert_close(f.graph.actual_set_value(&f.ctx.data, id), 3.0);
    // Per second: three crafts take in 6 iron and put out 9 plates.
    assert_close(f.graph.consume_rate(id, f.iron).unwrap(), 6.0);
    assert_close(f.graph.supply_rate(id, f.plate).unwrap(), 9.0);
    assert_eq!(f.graph.consume_rate(id, f.plate), None);
}

#[test]
fn fluids_use_the_default_quality_and_solids_the_recipe_quality() {
    let mut f = fixture();
    let rare = f.ctx.data.insert_quality(Quality::new("rare", "Rare", "c"));
    let water = f.ctx.fluid("water");
    let recipe = f.recipe;
    f.ctx
        .data
        .recipe_add_ingredient(recipe, water.item, 10.0, f64::NAN, f64::NAN);
    f.ctx.data.recipe_add_product(recipe, water.item, 1.0, 0.0, f64::NAN);

    let recipe = RecipeQualityPair::new(recipe, rare);
    let assembler = AssemblerQualityPair::new(f.assembler, f.quality());
    let id = f
        .graph
        .create_recipe_node_with(&f.ctx.data, recipe, assembler, Point::default());
    let node = f.recipe_node(id);

    let solid = |item: ItemQualityPair| ItemQualityPair::new(item.item, rare);
    assert_eq!(node.inputs(), [solid(f.iron), water]);
    assert_eq!(node.outputs(), [solid(f.plate), water]);
}

/// Normal -> uncommon -> rare, with the chance to roll on of 1 and 0.1.
fn quality_chain(f: &mut Fixture) -> (QualityId, QualityId, ModuleId) {
    let normal = f.quality();
    let uncommon = f.ctx.data.insert_quality(Quality::new("uncommon", "Uncommon", "b"));
    let rare = f.ctx.data.insert_quality(Quality::new("rare", "Rare", "c"));
    f.ctx.data[normal].next = Some(uncommon);
    f.ctx.data[normal].next_probability = 1.0;
    f.ctx.data[uncommon].next = Some(rare);
    f.ctx.data[uncommon].next_probability = 0.1;
    let mut module = Module::new("quality-1", "quality-1");
    module.quality = 0.1;
    let module = f.ctx.data.insert_module(module);
    (uncommon, rare, module)
}

#[test]
fn quality_bonus_spreads_products_over_quality_steps() {
    let mut f = fixture();
    let (uncommon, rare, quality_module) = quality_chain(&mut f);
    let id = f.node();
    let q = f.quality();
    f.edit(id, |n| {
        n.assembler_modules_mut().push(pair(quality_module, q));
        n.set_max_quality_steps(3);
    });
    let plate_item = f.plate.item;
    let plate = move |quality| ItemQualityPair::new(plate_item, quality);
    let node = f.recipe_node(id);

    // 3 plates; 10% of them roll up to uncommon, 10% of those on to rare.
    assert_eq!(node.outputs(), [plate(q), plate(uncommon), plate(rare)]);
    assert_close(node.output_rate_for(plate(q)).unwrap(), 2.7);
    assert_close(node.output_rate_for(plate(uncommon)).unwrap(), 0.27);
    assert_close(node.output_rate_for(plate(rare)).unwrap(), 0.03);
    // The step count limits the chain.
    f.edit(id, |n| n.set_max_quality_steps(2));
    let node = f.recipe_node(id);
    assert_eq!(node.outputs(), [plate(q), plate(uncommon)]);
    assert_close(node.output_rate_for(plate(uncommon)).unwrap(), 0.3);
    f.edit(id, |n| n.set_max_quality_steps(1));
    assert_eq!(f.recipe_node(id).outputs(), [plate(q)]);
}

#[test]
fn quality_chain_stops_at_a_disabled_quality_and_without_a_bonus() {
    let mut f = fixture();
    let (uncommon, rare, quality_module) = quality_chain(&mut f);
    let id = f.node();
    let q = f.quality();
    f.edit(id, |n| {
        n.assembler_modules_mut().push(pair(quality_module, q));
        n.set_max_quality_steps(3);
    });
    f.ctx.data[rare].set_enabled(false);
    f.edit(id, |_| ());
    let plate_item = f.plate.item;
    let plate = move |quality| ItemQualityPair::new(plate_item, quality);
    let node = f.recipe_node(id);
    assert_eq!(node.outputs(), [plate(q), plate(uncommon)]);
    assert_close(node.output_rate_for(plate(uncommon)).unwrap(), 0.3);
    assert_close(node.output_rate_for(plate(q)).unwrap(), 2.7);

    f.edit(id, |n| n.assembler_modules_mut().clear());
    assert_eq!(f.recipe_node(id).outputs(), [plate(q)]);
    assert_close(f.recipe_node(id).output_rate_for(plate(q)).unwrap(), 3.0);
}

#[test]
fn changing_max_quality_steps_in_the_graph_drops_stale_links() {
    let mut f = fixture();
    let (uncommon, _, quality_module) = quality_chain(&mut f);
    let id = f.node();
    let q = f.quality();
    f.graph.max_quality_steps = 2;
    f.edit(id, |n| {
        n.assembler_modules_mut().push(pair(quality_module, q));
        n.set_max_quality_steps(2);
    });
    let uncommon_plate = ItemQualityPair::new(f.plate.item, uncommon);
    let consumer = f
        .graph
        .create_consumer_node(&f.ctx.data, uncommon_plate, Point::default());
    f.graph.create_link(&f.ctx.data, id, consumer, uncommon_plate).unwrap();
    assert_eq!(f.graph.links().count(), 1);

    f.graph.max_quality_steps = 1;
    f.graph.update_node_max_qualities(&f.ctx.data);
    assert_eq!(f.recipe_node(id).max_quality_steps(), 1);
    assert_eq!(f.graph.links().count(), 0);
}

#[test]
fn reactors_add_the_neighbour_bonus_at_the_default_quality() {
    let mut f = fixture();
    let mut reactor = Entity::new("reactor", "reactor", EntityKind::Reactor, EnergySource::Electric);
    reactor.neighbour_bonus = 1.0;
    let reactor = f.ctx.data.insert_entity(reactor);
    let id = f.node_in(reactor);
    let (q, prod) = (f.quality(), f.prod);
    f.edit(id, |n| {
        n.set_neighbour_count(2.0);
        n.assembler_modules_mut().push(pair(prod, q));
    });
    // 3 + 1 * 2; productivity does not apply.
    assert_close(f.recipe_node(id).output_rate_for(f.plate).unwrap(), 5.0);
}

#[test]
fn a_beacon_can_hold_more_than_six_modules() {
    // `BeaconElement_Draw_WithMoreThanSixBeaconModules_DoesNotThrow`: 8 slots, 7 modules.
    let mut f = fixture();
    let (q, speed, beacon) = (f.quality(), f.speed, f.beacon);
    f.ctx.data[beacon].module_slots = 8;
    let recipe = RecipeQualityPair::new(f.recipe, q);
    f.graph.default_assembler_quality = Some(q);
    let id = f
        .graph
        .create_recipe_node(&f.ctx.data, recipe, Point::default())
        .unwrap();

    let data = &f.ctx.data;
    f.graph
        .edit_recipe(data, id, |n| {
            n.choose_beacon(data, Some(BeaconQualityPair::new(beacon, q)));
            for _ in 0..7 {
                n.beacon_modules_mut().push(pair(speed, q));
            }
        })
        .unwrap();
    let node = f.recipe_node(id);
    assert_eq!(node.beacon_modules().len(), 7);
    assert_eq!(node.beacon(), Some(BeaconQualityPair::new(beacon, q)));
    assert!(node.error_set().is_empty());
    assert_ne!(f.graph[id].state(), NodeState::Error);
    // A ninth module would be one too many.
    f.edit(id, |n| n.beacon_modules_mut().extend([pair(speed, q); 2]));
    assert!(
        f.recipe_node(id)
            .error_set()
            .contains(recipe_errors::B_MODULE_LIMIT_EXCEEDED)
    );
}

#[test]
fn burner_fuel_is_an_input_and_its_burn_result_an_output() {
    let mut f = fixture();
    let q = f.quality();
    let mut coal = Item::new("coal", "coal", f.ctx.subgroup, "z");
    coal.fuel_value = 4_000_000.0;
    let ash = f.ctx.data.insert_item(Item::new("ash", "ash", f.ctx.subgroup, "z"));
    coal.burn_result = Some(ash);
    let coal = f.ctx.data.insert_item(coal);
    let mut burner = Entity::new("burner", "burner", EntityKind::Assembler, EnergySource::Burner);
    burner.speeds.insert(q, 2.0);
    burner.energy_consumptions.insert(q, 150_000.0);
    burner.fuels.insert(coal);
    burner.available_override = true;
    let burner = f.ctx.data.insert_entity(burner);
    let id = f.node_in(burner);
    let (coal_pair, ash_pair) = (ItemQualityPair::new(coal, q), ItemQualityPair::new(ash, q));

    // Without a fuel: an error, and nothing extra.
    assert_eq!(f.graph[id].state(), NodeState::Error);
    assert_eq!(f.graph[id].errors(&f.ctx.data), ["> Burner Assembler has no fuel set!"]);

    f.edit(id, |n| n.set_fuel(Some(coal)));
    let node = f.recipe_node(id);
    // Craft time 2 s at speed 2 is 1 s; 150 kW from 4 MJ coal is 0.0375 coal per second.
    assert_eq!(node.inputs(), [f.iron, coal_pair]);
    assert_eq!(node.outputs(), [f.plate, ash_pair]);
    assert_close(node.input_rate_for(coal_pair).unwrap(), 0.0375);
    assert_close(node.output_rate_for(ash_pair).unwrap(), 0.0375);
    assert!(!node.is_fuel_part_of_recipe_inputs());
    assert!(!node.is_fuel_remains_part_of_recipe_outputs());
    assert!(node.error_set().is_empty());
    assert_close(node.total_assembler_fuel_consumption(&f.ctx.data, 60.0), 60.0 * 0.0375);

    // Nothing makes coal: the node warns.
    assert_eq!(f.graph[id].state(), NodeState::Warning);
    assert_eq!(f.graph[id].warnings(&f.ctx.data), ["X> No fuel can be produced."]);

    // A fuel that is also an ingredient adds to its amount.
    let recipe = f.recipe;
    f.ctx.data.recipe_add_ingredient(recipe, coal, 1.0, f64::NAN, f64::NAN);
    f.edit(id, |_| ());
    let node = f.recipe_node(id);
    assert_eq!(node.inputs(), [f.iron, coal_pair]);
    assert_close(node.input_rate_for(coal_pair).unwrap(), 1.0375);
    assert!(node.is_fuel_part_of_recipe_inputs());

    // Heavier consumption modules burn more fuel.
    let prod = f.prod;
    f.ctx.data[burner].module_slots = 1;
    f.ctx.data[burner].modules.insert(prod);
    f.edit(id, |n| n.assembler_modules_mut().push(pair(prod, q)));
    // Speed 0.95 and consumption 1.4: 2 / (2 * 0.95) * 0.0375 * 1.4
    assert_close(
        f.recipe_node(id).input_rate_for_fuel(&f.ctx.data, 1.0),
        2.0 / (2.0 * 0.95) * 0.0375 * 1.4,
    );
}

#[test]
fn a_temperature_fluid_burner_uses_the_incoming_temperature() {
    let mut f = fixture();
    let q = f.quality();
    let steam = f.ctx.fluid("steam");
    if let Some(fluid) = f.ctx.data[steam.item].fluid.as_mut() {
        fluid.default_temperature = 15.0;
        fluid.specific_heat_capacity = 0.2;
    }
    let mut burner = Entity::new(
        "steam-burner",
        "steam-burner",
        EntityKind::Assembler,
        EnergySource::FluidBurner,
    );
    burner.speeds.insert(q, 2.0);
    burner.energy_consumptions.insert(q, 150_000.0);
    burner.is_temperature_fluid_burner = true;
    burner.fuels.insert(steam.item);
    let burner = f.ctx.data.insert_entity(burner);

    let recipe = RecipeQualityPair::new(f.recipe, q);
    let mut node = RecipeNode::new(&f.ctx.data, recipe, AssemblerQualityPair::new(burner, q), 0, 1.0);
    node.set_fuel(Some(steam.item));
    // Without a temperature: the fallback rate of 0.01.
    assert_close(node.input_rate_for_fuel(&f.ctx.data, 1.0), 0.01);
    // 150 kW over (515 - 15) * 0.2 per unit; the craft takes 1 s.
    node.set_fuel_temperatures(foreskin_data::model::FRange::new(515.0, 515.0));
    assert_close(node.input_rate_for_fuel(&f.ctx.data, 1.0), 1500.0);
    node.update_inputs_and_outputs(&f.ctx.data, 1.0);
    assert_close(node.input_rate_for(steam).unwrap(), 1500.0);

    // Several temperatures reaching the fuel is a warning.
    let range = foreskin_data::model::FRange::new(500.0, 600.0);
    node.evaluate(&f.ctx.data, true, true, range);
    assert!(
        node.warning_set()
            .contains(recipe_warnings::TEMPERATURE_FLUID_BURNER_INVALID_LINKS)
    );
    node.evaluate(&f.ctx.data, true, true, foreskin_data::model::FRange::new(515.0, 515.0));
    assert!(
        !node
            .warning_set()
            .contains(recipe_warnings::TEMPERATURE_FLUID_BURNER_INVALID_LINKS)
    );
}

#[test]
fn removing_the_fuel_drops_its_links() {
    let mut f = fixture();
    let coal = f.ctx.item("coal");
    f.ctx.data[coal.item].fuel_value = 4_000_000.0;
    let mut burner = Entity::new("burner", "burner", EntityKind::Assembler, EnergySource::Burner);
    burner.fuels.insert(coal.item);
    let burner = f.ctx.data.insert_entity(burner);
    let id = f.node_in(burner);
    f.edit(id, |n| n.set_fuel(Some(coal.item)));
    let supplier = f.graph.create_supplier_node(&f.ctx.data, coal, Point::default());
    f.graph.create_link(&f.ctx.data, supplier, id, coal).unwrap();
    assert_eq!(f.graph[id].input_links().len(), 1);

    f.edit(id, |n| n.set_fuel(None));
    assert_eq!(f.graph[id].input_links().len(), 0);
    assert_eq!(f.graph.links().count(), 0);
    assert_eq!(f.recipe_node(id).inputs(), [f.iron]);
}
