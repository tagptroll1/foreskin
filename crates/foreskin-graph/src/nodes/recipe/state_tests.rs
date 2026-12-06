//! Error and warning sets and messages of the recipe node, generators, and the defaults a new
//! node starts with.

use foreskin_data::model::{DataObject, EnergySource, Entity, EntityId, EntityKind, Quality, Recipe, RecipeId};

use super::tests::{assert_close, fixture, recipe_node};
use super::*;
use crate::graph::{Graph, GraphError};
use crate::nodes::{NodeState, Point, Resolution};
use crate::quality::{AssemblerQualityPair, BeaconQualityPair, ItemQualityPair, ModuleQualityPair, RecipeQualityPair};
use crate::selectors::{AssemblerStyle, FuelSelector, ModuleStyle};
use crate::test_util::TestContext;

fn pair(module: foreskin_data::model::ModuleId, quality: foreskin_data::model::QualityId) -> ModuleQualityPair {
    ModuleQualityPair::new(module, quality)
}

#[test]
fn a_missing_recipe_is_the_only_error_message() {
    let mut f = fixture();
    let id = f.node();
    let recipe = f.recipe;
    f.ctx.data[recipe].is_missing = true;
    f.graph.update_node_states(&f.ctx.data, false);

    assert_eq!(f.graph[id].state(), NodeState::Error);
    assert_eq!(
        f.graph[id].errors(&f.ctx.data),
        ["> Recipe \"make-plate\" doesnt exist in preset!"]
    );
    assert_eq!(f.graph.error_resolutions(id), [Resolution::DeleteNode]);
}

#[test]
fn too_many_modules_in_assembler_and_beacon() {
    let mut f = fixture();
    let (id, q, prod, speed) = (f.node(), f.quality(), f.prod, f.speed);
    f.edit(id, |n| n.assembler_modules_mut().extend([pair(prod, q); 3]));
    assert_eq!(f.graph[id].state(), NodeState::Error);
    assert!(
        f.recipe_node(id)
            .error_set()
            .contains(recipe_errors::A_MODULE_LIMIT_EXCEEDED)
    );
    assert_eq!(
        f.graph[id].errors(&f.ctx.data),
        ["> Assembler has too many modules (3/2)!"]
    );

    // Beacon modules without a beacon are too many as well.
    f.edit(id, |n| {
        n.assembler_modules_mut().clear();
        n.beacon_modules_mut().push(pair(speed, q));
    });
    assert_eq!(f.recipe_node(id).error_set(), recipe_errors::B_MODULE_LIMIT_EXCEEDED);
    assert_eq!(f.graph[id].errors(&f.ctx.data), ["> Beacon has too many modules!"]);
}

#[test]
fn a_beacon_module_with_a_missing_quality_is_flagged_as_an_assembler_module() {
    let mut f = fixture();
    let (id, q, speed, beacon) = (f.node(), f.quality(), f.speed, f.beacon);
    let ghost = f.ctx.data.insert_quality(Quality::new("ghost", "Ghost", "d"));
    f.ctx.data[ghost].is_missing = true;
    f.edit(id, |n| {
        n.set_beacon(Some(BeaconQualityPair::new(beacon, q)));
        n.beacon_modules_mut().push(pair(speed, ghost));
    });

    let set = f.recipe_node(id).error_set();
    assert!(set.contains(recipe_errors::A_MODULE_QUALITY_MISSING));
    assert!(!set.contains(recipe_errors::B_MODULE_QUALITY_MISSING));
    assert_eq!(
        f.graph[id].errors(&f.ctx.data),
        ["> Assembler's Module's Quality \"Ghost\" doesnt exist in preset!"]
    );
}

#[test]
fn a_burner_needs_a_fuel_that_it_burns() {
    let mut f = fixture();
    let coal = f.ctx.item("coal").item;
    let wood = f.ctx.item("wood").item;
    let mut burner = Entity::new("burner", "burner", EntityKind::Assembler, EnergySource::Burner);
    burner.fuels.insert(coal);
    let burner = f.ctx.data.insert_entity(burner);
    let id = f.node_in(burner);
    assert!(
        f.recipe_node(id)
            .error_set()
            .contains(recipe_errors::BURNER_NO_FUEL_SET)
    );

    f.edit(id, |n| n.set_fuel(Some(wood)));
    assert_eq!(f.recipe_node(id).error_set(), recipe_errors::INVALID_FUEL);
    assert_eq!(
        f.graph[id].errors(&f.ctx.data),
        ["> Burner Assembler has an invalid fuel set!"]
    );

    // A burnt item that is not what the fuel leaves.
    f.ctx.data[coal].burn_result = Some(wood);
    let data = &f.ctx.data;
    f.graph
        .edit_recipe(data, id, |n| {
            n.set_fuel(Some(coal));
            n.set_burnt_override(data, Some(coal));
        })
        .unwrap();
    assert_eq!(f.recipe_node(id).error_set(), recipe_errors::INVALID_FUEL_REMAINS);
    assert_eq!(
        f.graph[id].errors(&f.ctx.data),
        ["> Burning result doesnt match fuel's burn result!"]
    );
}

#[test]
fn disabled_and_unavailable_things_warn() {
    let mut f = fixture();
    let (id, q, prod, beacon) = (f.node(), f.quality(), f.prod, f.beacon);
    let recipe = f.recipe;
    f.ctx.data[recipe].set_enabled(false);
    f.ctx.data[recipe].available = false;
    f.graph.update_node_states(&f.ctx.data, false);
    assert_eq!(f.graph[id].state(), NodeState::Warning);
    assert_eq!(
        f.graph[id].warnings(&f.ctx.data),
        [
            "X> Selected recipe is disabled.",
            "X> Selected recipe is unavailable in regular play."
        ]
    );

    f.ctx.data[recipe].set_enabled(true);
    f.ctx.data[recipe].available = true;
    f.ctx.data[prod].set_enabled(false);
    f.ctx.data[beacon].set_enabled(false);
    f.edit(id, |n| {
        n.assembler_modules_mut().push(pair(prod, q));
        n.set_beacon(Some(BeaconQualityPair::new(beacon, q)));
    });
    assert_eq!(
        f.graph[id].warnings(&f.ctx.data),
        [
            "> Some selected assembler modules are disabled.",
            "> Selected beacon is disabled."
        ]
    );

    // A disabled quality only sets the flag.
    f.ctx.data[q].set_enabled(false);
    f.graph.update_node_states(&f.ctx.data, false);
    let set = f.recipe_node(id).warning_set();
    assert!(set.contains(recipe_warnings::ASSEMBLER_QUALITY_DISABLED));
    assert!(set.contains(recipe_warnings::A_MODULES_QUALITY_DISABLED));
    assert!(set.contains(recipe_warnings::BEACON_QUALITY_DISABLED));
}

#[test]
fn no_enabled_assembler_replaces_the_assembler_messages() {
    let mut f = fixture();
    let id = f.node();
    let test_assembler = f.ctx.assembler("§§test:assembler");
    let assembler = f.assembler;
    f.ctx.data[assembler].set_enabled(false);
    f.ctx.data[test_assembler].set_enabled(false);
    f.graph.update_node_states(&f.ctx.data, false);

    let set = f.recipe_node(id).warning_set();
    assert!(set.contains(recipe_warnings::ASSEMBLER_DISABLED));
    assert!(set.contains(recipe_warnings::NO_AVAILABLE_ASSEMBLERS));
    assert_eq!(
        f.graph[id].warnings(&f.ctx.data),
        ["X> No enabled assemblers for this recipe."]
    );
}

#[test]
fn errors_hide_warnings() {
    let mut f = fixture();
    let (id, q, prod) = (f.node(), f.quality(), f.prod);
    let recipe = f.recipe;
    f.ctx.data[recipe].set_enabled(false);
    f.edit(id, |n| n.assembler_modules_mut().extend([pair(prod, q); 3]));

    assert_eq!(f.graph[id].state(), NodeState::Error);
    assert!(f.recipe_node(id).warning_set().is_empty());
    assert!(f.graph[id].warnings(&f.ctx.data).is_empty());
}

#[test]
fn recipe_node_description() {
    let mut f = fixture();
    let id = f.node();
    assert_eq!(
        f.graph[id].describe(&f.ctx.data),
        "Recipe node for: make-plate (normal)"
    );
}

/// A generator burning steam made at 165 degrees; operating at 500, nothing below 15.
#[test]
fn generators_depend_on_the_incoming_temperature() {
    let mut f = fixture();
    let q = f.quality();
    let steam = f.ctx.fluid("steam");
    if let Some(fluid) = f.ctx.data[steam.item].fluid.as_mut() {
        fluid.default_temperature = 15.0;
    }
    let mut engine = Entity::new("engine", "engine", EntityKind::Generator, EnergySource::Electric);
    engine.operation_temperature = 500.0;
    engine.energy_productions.insert(q, 900_000.0);
    engine.available_override = true;
    let engine = f.ctx.data.insert_entity(engine);
    let burn = f.ctx.recipe("burn-steam");
    f.ctx.data.recipe_add_ingredient(burn, steam.item, 1.0, 15.0, 500.0);
    f.ctx.data.link_recipe_assembler(burn, engine);
    let make = f.ctx.recipe("make-steam");
    f.ctx.data.recipe_add_product(make, steam.item, 1.0, 0.0, 165.0);

    let producer = f.ctx.recipe_node(&mut f.graph, make, Point::default());
    let recipe = RecipeQualityPair::new(burn, q);
    let consumer = f.graph.create_recipe_node_with(
        &f.ctx.data,
        recipe,
        AssemblerQualityPair::new(engine, q),
        Point::default(),
    );
    let link = f.graph.create_link(&f.ctx.data, producer, consumer, steam).unwrap();
    assert!(f.graph[link].is_valid());
    f.graph.set_link_throughput_per_sec(link, 2.0);
    f.graph.set_solved_rate(consumer, 1.0);

    let data = &f.ctx.data;
    let node = recipe_node(&f.graph, consumer);
    assert_close(node.generator_minimum_temperature(data).unwrap(), 15.1);
    assert_close(node.generator_maximum_temperature(data).unwrap(), 500.0);
    assert_eq!(f.graph.generator_average_temperature(data, producer), None);
    assert_close(f.graph.generator_average_temperature(data, consumer).unwrap(), 165.0);

    // (165 - 15) / (500 - 15) of the full 900 kW, for one generator.
    let production = 900_000.0 * (150.0 / 485.0);
    assert_close(node.generator_effectivity(data, 165.0).unwrap(), 150.0 / 485.0);
    assert_close(node.generator_electrical_production(data, 165.0), production);
    let totals = f.graph.recipe_totals(data, consumer).unwrap();
    assert_close(totals.assemblers, 1.0);
    assert_close(totals.generator_electrical_production, production);

    // Hotter than the operating temperature is capped; nothing flowing in assumes it.
    assert_close(node.generator_electrical_production(data, 900.0), 900_000.0);
    f.graph.delete_link(data, link).unwrap();
    assert_close(f.graph.generator_average_temperature(data, consumer).unwrap(), 500.0);
    assert_close(
        f.graph
            .recipe_totals(data, consumer)
            .unwrap()
            .generator_electrical_production,
        900_000.0,
    );
}

fn add_assembler(
    ctx: &mut TestContext,
    recipe: RecipeId,
    name: &str,
    source: EnergySource,
    speed: f64,
    slots: i32,
) -> EntityId {
    let mut entity = Entity::new(name, name, EntityKind::Assembler, source);
    entity.speeds.insert(ctx.quality, speed);
    entity.module_slots = slots;
    entity.available_override = true;
    let id = ctx.data.insert_entity(entity);
    ctx.data.link_recipe_assembler(recipe, id);
    id
}

#[test]
fn new_nodes_take_the_default_assembler_modules_and_fuel() {
    let mut ctx = TestContext::new();
    let q = ctx.quality;
    let recipe = ctx.recipe("r");
    let coal = ctx.item("coal").item;
    ctx.item("sp");
    let slow = add_assembler(&mut ctx, recipe, "slow", EnergySource::Electric, 0.5, 2);
    let fast = add_assembler(&mut ctx, recipe, "fast", EnergySource::Electric, 2.0, 3);
    let burner = add_assembler(&mut ctx, recipe, "burner", EnergySource::Burner, 1.0, 0);
    ctx.data[burner].fuels.insert(coal);
    let mut module = foreskin_data::model::Module::new("sp", "sp");
    module.speed = 0.2;
    let module = ctx.data.insert_module(module);
    ctx.data[fast].modules.insert(module);
    ctx.data[recipe].assembler_modules.insert(module);

    let mut graph = ctx.graph();
    let recipe_pair = RecipeQualityPair::new(recipe, q);
    let create = |graph: &mut Graph| {
        let id = graph
            .create_recipe_node(&ctx.data, recipe_pair, Point::default())
            .unwrap();
        recipe_node(graph, id).clone()
    };

    // Worst non-burner, no modules.
    let node = create(&mut graph);
    assert_eq!(node.assembler(), slow);
    assert!(node.assembler_modules().is_empty());
    assert_eq!(node.fuel(), None);

    graph.assembler_style = AssemblerStyle::Best;
    graph.module_style = ModuleStyle::Speed;
    let node = create(&mut graph);
    assert_eq!(node.assembler(), fast);
    assert_eq!(node.assembler_modules(), [pair(module, q); 3]);
    assert_eq!(node.fuel(), None);

    graph.assembler_style = AssemblerStyle::WorstBurner;
    let node = create(&mut graph);
    assert_eq!(node.assembler(), burner);
    assert_eq!(node.fuel(), Some(coal));
    assert!(node.assembler_modules().is_empty());
    assert_eq!(graph.fuel_selector.fuel_priority(), [coal]);
    assert!(node.error_set().is_empty());
}

#[test]
fn changing_the_assembler_fixes_fuel_modules_and_beacon() {
    let mut ctx = TestContext::new();
    let q = ctx.quality;
    let recipe = ctx.recipe("r");
    let coal = ctx.item("coal").item;
    ctx.item("sp");
    let fast = add_assembler(&mut ctx, recipe, "fast", EnergySource::Electric, 2.0, 3);
    let burner = add_assembler(&mut ctx, recipe, "burner", EnergySource::Burner, 1.0, 0);
    ctx.data[burner].fuels.insert(coal);
    let beacon = ctx
        .data
        .insert_entity(Entity::new_beacon("beacon", "beacon", EnergySource::Electric));
    let mut module = foreskin_data::model::Module::new("sp", "sp");
    module.speed = 0.2;
    let module = ctx.data.insert_module(module);
    ctx.data[fast].modules.insert(module);
    ctx.data[beacon].modules.insert(module);
    ctx.data[recipe].assembler_modules.insert(module);

    let mut graph = ctx.graph();
    let id = graph.create_recipe_node_with(
        &ctx.data,
        RecipeQualityPair::new(recipe, q),
        AssemblerQualityPair::new(fast, q),
        Point::default(),
    );
    let mut fuels = FuelSelector::new();
    let data = &ctx.data;
    let beacon_pair = BeaconQualityPair::new(beacon, q);
    graph
        .edit_recipe(data, id, |n| {
            n.assembler_modules_mut().extend([pair(module, q); 5]);
            n.choose_beacon(data, Some(beacon_pair));
            n.set_beacon_count(3.0);
            // Too many for 3 slots: change_assembler to the same assembler trims them.
            n.change_assembler(data, AssemblerQualityPair::new(fast, q), &mut fuels);
        })
        .unwrap();
    let node = recipe_node(&graph, id);
    assert_eq!(node.assembler_modules().len(), 3);
    assert_eq!(node.beacon(), Some(beacon_pair));

    // A burner takes none of the modules, so the beacon has none to work with either.
    graph
        .edit_recipe(data, id, |n| {
            n.change_assembler(data, AssemblerQualityPair::new(burner, q), &mut fuels);
        })
        .unwrap();
    let node = recipe_node(&graph, id);
    assert!(node.assembler_modules().is_empty());
    assert_eq!(node.beacon(), None);
    assert_eq!(node.beacon_count(), 0.0);
    assert_eq!(node.fuel(), Some(coal));
    assert_eq!(node.inputs(), [ItemQualityPair::new(coal, q)]);

    // Back to an electric assembler: no fuel.
    graph
        .edit_recipe(data, id, |n| {
            n.change_assembler(data, AssemblerQualityPair::new(fast, q), &mut fuels);
        })
        .unwrap();
    assert_eq!(recipe_node(&graph, id).fuel(), None);
}

#[test]
fn creating_nodes_fails_without_assembler_or_default_quality() {
    let mut ctx = TestContext::new();
    let q = ctx.quality;
    let empty = ctx.data.insert_recipe(Recipe::new("empty", "empty", ctx.subgroup, "z"));
    let mut graph = ctx.graph();
    assert_eq!(
        graph.create_recipe_node(&ctx.data, RecipeQualityPair::new(empty, q), Point::default()),
        Err(GraphError::NoAssembler(empty))
    );

    let recipe = ctx.recipe("r");
    let mut graph = Graph::new();
    assert_eq!(
        graph.create_recipe_node(&ctx.data, RecipeQualityPair::new(recipe, q), Point::default()),
        Err(GraphError::NoDefaultAssemblerQuality)
    );
    assert_eq!(
        graph.edit_recipe(&ctx.data, crate::nodes::NodeId(9), |_| ()),
        Err(GraphError::UnknownNode(crate::nodes::NodeId(9)))
    );
}
