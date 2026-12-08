//! What the editors' controls do to the session.

use std::sync::Arc;

use foreskin_data::load::{LoadOptions, Preset, load_preset};
use foreskin_data::model::{DataCache, EntityId, EntityKind, ItemId, ModuleId};
use foreskin_graph::graph::Graph;
use foreskin_graph::nodes::{NodeId, Point, RateType, RecipeNode};
use foreskin_graph::quality::{ItemQualityPair, RecipeQualityPair};
use foreskin_graph::session::{ModuleTarget, Session};

use super::flow::{FlowCommand, FlowEditor};
use super::recipe::info::{assembler_info, beacon_info};
use super::recipe::options::{self, Mark};
use super::recipe::{RecipeCommand, RecipeEditor, recipe_node};
use super::{Editor, Editors};

fn session() -> Session {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/presets");
    let load = LoadOptions {
        load_icons: false,
        filter_recipes: true,
    };
    let data = load_preset(&Preset::new("Factorio 2.0 Vanilla", dir), load, |_, _| {}).unwrap();
    let mut graph = Graph::new();
    graph.default_assembler_quality = Some(data.default_quality());
    Session::new(graph, Arc::new(data))
}

fn entity(data: &DataCache, name: &str) -> EntityId {
    data.assemblers().get(name).copied().unwrap()
}

fn module(data: &DataCache, name: &str) -> ModuleId {
    data.modules().get(name).copied().unwrap()
}

fn item(data: &DataCache, name: &str) -> ItemId {
    data.items().get(name).copied().unwrap()
}

fn add_recipe(session: &mut Session, name: &str) -> NodeId {
    let data = session.data();
    let recipe = data.recipes().get(name).copied().unwrap();
    let pair = RecipeQualityPair::new(recipe, data.default_quality());
    session.create_recipe_node(pair, Point::new(0, 0)).unwrap()
}

fn open(session: &mut Session, name: &str) -> RecipeEditor {
    let id = add_recipe(session, name);
    RecipeEditor::open(session, id).unwrap()
}

fn node<'a>(session: &'a Session, editor: &RecipeEditor) -> &'a RecipeNode {
    recipe_node(session, editor.node).unwrap()
}

fn close_to(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn assembler_and_fuel() {
    let mut s = session();
    let mut editor = open(&mut s, "iron-plate");
    let furnace = entity(s.data(), "stone-furnace");
    editor.apply(&mut s, RecipeCommand::Assembler(furnace));
    assert_eq!(node(&s, &editor).assembler(), furnace);
    assert!(node(&s, &editor).fuel().is_some());
    let marked = options::assemblers(s.data(), node(&s, &editor), editor.selected_quality());
    assert!(marked.iter().any(|c| c.value == furnace && c.mark == Mark::Selected));

    let solid = item(s.data(), "solid-fuel");
    editor.apply(&mut s, RecipeCommand::Fuel(solid));
    assert_eq!(node(&s, &editor).fuel(), Some(solid));
    let fuels = options::fuels(s.data(), node(&s, &editor));
    assert!(fuels.iter().any(|c| c.value == solid && c.mark == Mark::Selected));
    let info = assembler_info(&s, editor.node).unwrap();
    assert_eq!(info.rate_label, "# of Assemblers:");
    assert!(info.energy.contains(" fuel / "), "{}", info.energy);

    let electric = entity(s.data(), "electric-furnace");
    editor.apply(&mut s, RecipeCommand::Assembler(electric));
    assert_eq!(node(&s, &editor).fuel(), None);
}

#[test]
fn assembler_modules() {
    let mut s = session();
    let mut editor = open(&mut s, "iron-gear-wheel");
    let machine = entity(s.data(), "assembling-machine-3");
    editor.apply(&mut s, RecipeCommand::Assembler(machine));
    s.clear_assembler_modules(&[editor.node]);
    let speed = module(s.data(), "speed-module");
    let efficiency = module(s.data(), "efficiency-module");
    let target = ModuleTarget::Assembler;
    let modules = |s: &Session, editor: &RecipeEditor| -> Vec<ModuleId> {
        node(s, editor).assembler_modules().iter().map(|m| m.module).collect()
    };

    editor.apply(&mut s, RecipeCommand::AddModule(target, speed));
    editor.apply(&mut s, RecipeCommand::FillModules(target, efficiency));
    assert_eq!(modules(&s, &editor), [speed, efficiency, efficiency, efficiency]);
    // No free slot.
    editor.apply(&mut s, RecipeCommand::AddModule(target, speed));
    assert_eq!(modules(&s, &editor).len(), 4);

    editor.apply(&mut s, RecipeCommand::RemoveModule(target, 0));
    editor.apply(&mut s, RecipeCommand::AddModule(target, speed));
    assert_eq!(modules(&s, &editor), [efficiency, efficiency, efficiency, speed]);
    editor.apply(&mut s, RecipeCommand::RemoveModules(target, 0));
    assert_eq!(modules(&s, &editor), [speed]);
}

#[test]
fn beacons_take_the_values_of_the_inputs() {
    let mut s = session();
    let mut editor = open(&mut s, "iron-gear-wheel");
    let machine = entity(s.data(), "assembling-machine-3");
    editor.apply(&mut s, RecipeCommand::Assembler(machine));
    let beacon = s.data().beacons().get("beacon").copied().unwrap();
    let values = |s: &Session, editor: &RecipeEditor| {
        let node = node(s, editor);
        (node.beacon_count(), node.beacons_per_assembler(), node.beacons_const())
    };

    editor.apply(&mut s, RecipeCommand::Beacon(beacon));
    assert_eq!(node(&s, &editor).beacon().map(|b| b.beacon), Some(beacon));
    editor.apply(&mut s, RecipeCommand::BeaconCount(8.0));
    editor.apply(&mut s, RecipeCommand::BeaconsPerAssembler(2.0));
    editor.apply(&mut s, RecipeCommand::BeaconsConst(4.0));
    assert_eq!(values(&s, &editor), (8.0, 2.0, 4.0));

    let speed = module(s.data(), "speed-module");
    editor.apply(&mut s, RecipeCommand::FillModules(ModuleTarget::Beacon, speed));
    assert_eq!(node(&s, &editor).beacon_modules().len(), 2);
    assert_eq!(beacon_info(&s, editor.node).unwrap().module_slots, "2");
    editor.apply(&mut s, RecipeCommand::RemoveModule(ModuleTarget::Beacon, 0));
    assert_eq!(node(&s, &editor).beacon_modules().len(), 1);

    // Picking it again removes it; the inputs keep their values for the next one.
    editor.apply(&mut s, RecipeCommand::Beacon(beacon));
    assert_eq!(node(&s, &editor).beacon(), None);
    assert_eq!(values(&s, &editor), (0.0, 0.0, 0.0));
    editor.apply(&mut s, RecipeCommand::Beacon(beacon));
    assert_eq!(values(&s, &editor), (8.0, 2.0, 4.0));
}

#[test]
fn counts_priority_and_key_node() {
    let mut s = session();
    let mut editor = open(&mut s, "iron-gear-wheel");
    let id = editor.node;

    editor.apply(&mut s, RecipeCommand::Assemblers(3.0));
    editor.apply(&mut s, RecipeCommand::RateType(RateType::Manual));
    assert_eq!(s.graph().node(id).unwrap().rate_type(), RateType::Manual);
    assert!(close_to(s.graph().desired_set_value(s.data(), id), 3.0));
    assert!(close_to(s.graph().actual_set_value(s.data(), id), 3.0));
    editor.apply(&mut s, RecipeCommand::Assemblers(5.0));
    assert!(close_to(s.graph().actual_set_value(s.data(), id), 5.0));
    editor.apply(&mut s, RecipeCommand::RateType(RateType::Auto));
    assert_eq!(s.graph().node(id).unwrap().rate_type(), RateType::Auto);

    editor.apply(&mut s, RecipeCommand::Neighbours(1.5));
    assert_eq!(node(&s, &editor).neighbour_count(), 1.5);
    editor.apply(&mut s, RecipeCommand::ExtraProductivity(20.0));
    assert!(close_to(node(&s, &editor).extra_productivity_bonus(), 0.2));
    editor.apply(&mut s, RecipeCommand::LowPriority(true));
    assert!(node(&s, &editor).low_priority());

    editor.apply(&mut s, RecipeCommand::KeyNode(true));
    assert_eq!(editor.title, s.graph().node(id).unwrap().key_node_title());
    editor.apply(&mut s, RecipeCommand::Title("Gears".into()));
    assert_eq!(s.graph().node(id).unwrap().key_node_title(), "Gears");

    editor.apply(&mut s, RecipeCommand::Quality(0));
    assert_eq!(s.graph().default_assembler_quality, Some(editor.selected_quality()));
}

#[test]
fn neighbours_and_extra_productivity_are_offered_where_they_work() {
    let mut s = session();
    let of_kind = |data: &DataCache, kind: EntityKind| {
        let mut recipes = data.recipes().iter();
        let found = recipes.find(|&(_, &r)| data[r].assemblers.iter().any(|a| data[a].kind == kind));
        found.map(|(name, _)| name.to_string()).unwrap()
    };
    let reactor = of_kind(s.data(), EntityKind::Reactor);
    let reactor = open(&mut s, &reactor);
    assert!(options::shows_neighbours(s.data(), node(&s, &reactor)));

    let gear = open(&mut s, "iron-gear-wheel");
    assert!(!options::shows_neighbours(s.data(), node(&s, &gear)));
    assert!(!options::shows_extra_productivity(s.graph(), s.data(), node(&s, &gear)));
    s.update(|graph, _| graph.enable_extra_productivity_for_non_miners = true);
    assert!(options::shows_extra_productivity(s.graph(), s.data(), node(&s, &gear)));
}

#[test]
fn flow_editor_sets_rate_and_key_node() {
    let mut s = session();
    let plate = item(s.data(), "iron-plate");
    let plate = ItemQualityPair::new(plate, s.data().default_quality());
    let supplier = s.create_supplier_node(plate, Point::new(0, 200));
    let consumer = s.create_consumer_node(plate, Point::new(0, 0));
    s.create_link(supplier, consumer, plate).unwrap();

    let mut editor = FlowEditor::open(&mut s, consumer).unwrap();
    editor.apply(&mut s, FlowCommand::RateType(RateType::Manual));
    editor.apply(&mut s, FlowCommand::Value(60.0));
    assert_eq!(s.graph().node(consumer).unwrap().rate_type(), RateType::Manual);
    assert!(close_to(s.graph().actual_set_value(s.data(), supplier), 60.0));
    assert_eq!(editor.simple_draw(&s), None);

    // Opening an auto node's editor stores what it shows.
    let shown = FlowEditor::open(&mut s, supplier).unwrap();
    assert!(close_to(shown.value, 60.0));
    assert!(close_to(s.graph().desired_set_value(s.data(), supplier), 60.0));
    assert_eq!(s.graph().node(supplier).unwrap().rate_type(), RateType::Auto);

    editor.apply(&mut s, FlowCommand::KeyNode(true));
    editor.apply(&mut s, FlowCommand::Title("Plates".into()));
    assert!(s.graph().node(consumer).unwrap().is_key_node());
    assert_eq!(s.graph().node(consumer).unwrap().key_node_title(), "Plates");

    let passthrough = s.create_passthrough_node(plate, Point::new(200, 0));
    let mut editor = FlowEditor::open(&mut s, passthrough).unwrap();
    for simple in [true, false] {
        editor.apply(&mut s, FlowCommand::SimpleDraw(simple));
        assert_eq!(editor.simple_draw(&s), Some(simple));
    }
}

#[test]
fn each_node_kind_gets_its_editor() {
    let mut s = session();
    let plate = item(s.data(), "iron-plate");
    let plate = ItemQualityPair::new(plate, s.data().default_quality());
    let supplier = s.create_supplier_node(plate, Point::new(0, 0));
    let recipe = add_recipe(&mut s, "iron-gear-wheel");

    let mut editors = Editors::default();
    editors.open(&mut s, supplier);
    assert!(matches!(editors.editor(), Some(Editor::Flow(_))));
    editors.open(&mut s, recipe);
    assert!(matches!(editors.editor(), Some(Editor::Recipe(_))));
    editors.close(&mut s);
    assert!(!editors.is_open());
}
