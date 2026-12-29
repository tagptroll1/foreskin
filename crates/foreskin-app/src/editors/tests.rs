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
use super::recipe::{
    MACHINES_PER_BEACON_HINT, RecipeCommand, RecipeEditor, machines_per_beacon, one_per_machine_beacon, recipe_node,
};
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
fn beacon_labels_have_hover_texts() {
    let hints = super::recipe::BEACON_INPUT_HINTS;
    assert_eq!(hints[0].0, "# Beacons:");
    assert_eq!(
        hints[0].1,
        "Beacons reaching each machine. Sets the speed, productivity and power effect on the machines. Does not change how many beacons are counted as built."
    );
    assert_eq!(hints[1].0, "/Assembler:");
    assert_eq!(
        hints[1].1,
        "Beacons built per machine, used for the #Beacons count and beacon power. Shared beacons count partly: a beacon shared by 2 machines is 0.5 per machine, one big beacon covering 8 machines is 0.125."
    );
    assert_eq!(hints[2].0, "Additional:");
    assert_eq!(
        hints[2].1,
        "Extra beacons built for the whole node on top of /Assembler, e.g. row end caps. Added once, not per machine."
    );
}

#[test]
fn one_per_machine_beacons_take_machines_per_beacon() {
    let mut s = session();
    let beacon = s.data().beacons().get("beacon").copied().unwrap();
    let mut editor = open(&mut s, "iron-gear-wheel");
    let machine = entity(s.data(), "assembling-machine-3");
    editor.apply(&mut s, RecipeCommand::Assembler(machine));
    editor.apply(&mut s, RecipeCommand::Beacon(beacon));
    let per = |s: &Session, editor: &RecipeEditor| node(s, editor).beacons_per_assembler();

    // Vanilla beacons stack: "/Assembler:" stays.
    assert!(!one_per_machine_beacon(&s, node(&s, &editor)));

    // Space Exploration: nothing at 2 beacons.
    let data = s.data_mut().unwrap()[beacon].beacon_mut().unwrap();
    data.profile[1] = 1.0;
    data.profile[2..].fill(0.0);
    assert!(one_per_machine_beacon(&s, node(&s, &editor)));
    assert_eq!(
        MACHINES_PER_BEACON_HINT,
        (
            "Machines/Beacon:",
            "Machines covered by one beacon. This beacon disables a machine reached by more than one, so each machine gets at most one. 8 machines per beacon = 1 beacon built for every 8 machines."
        )
    );

    editor.apply(&mut s, RecipeCommand::MachinesPerBeacon(8.0));
    assert_eq!(per(&s, &editor), 0.125);
    assert_eq!(machines_per_beacon(per(&s, &editor)), 8.0);
    editor.apply(&mut s, RecipeCommand::MachinesPerBeacon(0.0));
    assert_eq!(per(&s, &editor), 0.0);
    assert_eq!(machines_per_beacon(0.0), 0.0);

    // The 0 -> 1 bump shows as 1 machine per beacon.
    editor.apply(&mut s, RecipeCommand::BeaconCount(8.0));
    assert_eq!(machines_per_beacon(per(&s, &editor)), 1.0);

    // Switching beacons keeps the stored value.
    editor.apply(&mut s, RecipeCommand::MachinesPerBeacon(8.0));
    editor.apply(&mut s, RecipeCommand::Beacon(beacon));
    editor.apply(&mut s, RecipeCommand::Beacon(beacon));
    assert_eq!(per(&s, &editor), 0.125);
}

#[test]
fn first_beacons_build_one_per_machine_once() {
    let mut s = session();
    let mut editor = open(&mut s, "iron-gear-wheel");
    let machine = entity(s.data(), "assembling-machine-3");
    editor.apply(&mut s, RecipeCommand::Assembler(machine));
    let beacon = s.data().beacons().get("beacon").copied().unwrap();
    editor.apply(&mut s, RecipeCommand::Beacon(beacon));
    let per = |s: &Session, editor: &RecipeEditor| node(s, editor).beacons_per_assembler();

    editor.apply(&mut s, RecipeCommand::BeaconCount(8.0));
    assert_eq!(per(&s, &editor), 1.0);
    editor.apply(&mut s, RecipeCommand::BeaconsPerAssembler(0.0));
    editor.apply(&mut s, RecipeCommand::BeaconCount(12.0));
    assert_eq!(per(&s, &editor), 0.0);
    editor.apply(&mut s, RecipeCommand::BeaconCount(0.0));
    editor.apply(&mut s, RecipeCommand::BeaconsPerAssembler(2.0));
    editor.apply(&mut s, RecipeCommand::BeaconCount(8.0));
    assert_eq!(per(&s, &editor), 2.0);
    editor.apply(&mut s, RecipeCommand::BeaconCount(0.0));
    assert_eq!(per(&s, &editor), 2.0);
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
fn drills_and_pumpjacks_take_beacons() {
    let mut s = session();
    let beacon = s.data().beacons().get("beacon").copied().unwrap();
    let speed = module(s.data(), "speed-module");
    for (recipe, machine) in [
        ("§§r:e:crude-oil", "pumpjack"),
        ("§§r:e:iron-ore", "electric-mining-drill"),
    ] {
        let mut editor = open(&mut s, recipe);
        let machine = entity(s.data(), machine);
        editor.apply(&mut s, RecipeCommand::Assembler(machine));
        s.clear_assembler_modules(&[editor.node]);
        let offered = options::beacons(s.data(), node(&s, &editor), editor.selected_quality());
        assert!(offered.iter().any(|c| c.value == beacon));

        editor.apply(&mut s, RecipeCommand::Beacon(beacon));
        let modules = options::beacon_module_options(s.data(), node(&s, &editor));
        assert!(modules.iter().any(|c| c.value == speed));

        let multipliers = |s: &Session, editor: &RecipeEditor| {
            let node = node(s, editor);
            (
                node.speed_multiplier(s.data(), 1.0),
                node.consumption_multiplier(s.data()),
            )
        };
        let before = multipliers(&s, &editor);
        editor.apply(&mut s, RecipeCommand::FillModules(ModuleTarget::Beacon, speed));
        editor.apply(&mut s, RecipeCommand::BeaconCount(8.0));
        let after = multipliers(&s, &editor);
        assert!(after.0 > before.0 && after.1 > before.1, "{before:?} {after:?}");
    }
}

#[test]
fn machines_without_module_effects_take_no_beacons() {
    let mut s = session();
    for (recipe, machine) in [
        ("§§r:e:iron-ore", "burner-mining-drill"),
        ("§§r:e:water", "offshore-pump"),
    ] {
        let mut editor = open(&mut s, recipe);
        let machine = entity(s.data(), machine);
        editor.apply(&mut s, RecipeCommand::Assembler(machine));
        assert_eq!(node(&s, &editor).assembler(), machine);
        let offered = options::beacons(s.data(), node(&s, &editor), editor.selected_quality());
        assert!(offered.is_empty());
        assert!(!options::shows_beacon_modules(s.data(), node(&s, &editor)));
    }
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

mod template_pick {
    use std::collections::BTreeMap;

    use foreskin_map::geometry::TilePosition;
    use foreskin_map::plan::{PlanDirection, PlanId, PlannedEntity};
    use foreskin_template::{Axis, Entry, PrototypeFacts, Repeat, StatsError, Template};

    use super::super::recipe::MAX_BEACONS;
    use super::super::recipe::template_pick::{Candidate, Numbers, Picker, matching, plan};
    use super::*;

    const MACHINE: &str = "assembling-machine-3";

    fn placed(id: u32, name: &str, x: i32) -> PlannedEntity {
        PlannedEntity {
            id: PlanId(id),
            name: name.into(),
            position: TilePosition::new(x, 0),
            direction: PlanDirection::North,
            recipe: None,
            size: (3, 3),
            settings: None,
        }
    }

    fn facts(kind: &str, beacon: Option<f64>) -> PrototypeFacts {
        PrototypeFacts {
            kind: kind.into(),
            electric: true,
            beacon_supply_distance: beacon,
            module_slots: Some(2),
            ..PrototypeFacts::default()
        }
    }

    fn template(name: &str, machine: &str, beacon: &str, repeat: Option<Repeat>) -> Template {
        Template {
            name: name.into(),
            entities: vec![placed(1, machine, 0), placed(2, beacon, 4)],
            prototypes: BTreeMap::from([
                (machine.to_string(), facts("assembling-machine", None)),
                (beacon.to_string(), facts("beacon", Some(3.0))),
            ]),
            repeat,
        }
    }

    fn entry(template: Template) -> Entry {
        Entry {
            stem: template.name.clone(),
            template,
        }
    }

    fn numbers(reaching: f64, per_machine: f64) -> Numbers {
        Numbers { reaching, per_machine }
    }

    fn open_with(s: &mut Session, candidates: Vec<Candidate>) -> RecipeEditor {
        let mut editor = open(s, "iron-gear-wheel");
        let machine = entity(s.data(), MACHINE);
        editor.apply(s, RecipeCommand::Assembler(machine));
        editor.picker = Some(Picker {
            machine: "Assembling machine 3".into(),
            candidates,
        });
        editor
    }

    #[test]
    fn templates_are_matched_by_the_assembler_name() {
        let entries = [
            entry(template("a", MACHINE, "beacon", None)),
            entry(template("b", "assembling-machine-2", "beacon", None)),
            entry(template("c", MACHINE, "beacon", None)),
            entry(Template::default()),
        ];
        let names: Vec<_> = matching(&entries, MACHINE).into_iter().map(|c| c.name).collect();
        assert_eq!(names, ["a", "c"]);
        assert!(matching(&entries, "stone-furnace").is_empty());
    }

    #[test]
    fn an_overlapping_template_is_listed_with_its_error() {
        let repeat = Some(Repeat {
            axis: Axis::Horizontal,
            period: 1,
        });
        let entries = [
            entry(template("ok", MACHINE, "beacon", None)),
            entry(template("overlap", MACHINE, "beacon", repeat)),
        ];
        let candidates = matching(&entries, MACHINE);
        assert_eq!(candidates.len(), 2);
        assert!(candidates[0].numbers.is_ok());
        assert_eq!(candidates[0].beacons, ["beacon"]);
        assert_eq!(candidates[1].numbers, Err(StatsError::Overlap));

        // Picking it does nothing.
        let mut s = session();
        let mut editor = open_with(&mut s, candidates);
        editor.apply(&mut s, RecipeCommand::ApplyTemplate(1));
        assert!(editor.picker.is_some());
        assert_eq!(node(&s, &editor).beacon(), None);
    }

    #[test]
    fn the_commands_follow_the_beacon() {
        let s = session();
        let beacon = s.data().beacons().get("beacon").copied().unwrap();
        let other = entity(s.data(), MACHINE);
        let available = [(beacon, "beacon".to_string()), (other, "other-beacon".to_string())];
        let one = ["beacon".to_string()];
        let both = [
            RecipeCommand::BeaconCount(4.5),
            RecipeCommand::BeaconsPerAssembler(1.25),
        ];

        let picked = plan(numbers(4.5, 1.25), &one, &available, None);
        assert_eq!(
            picked.commands,
            [vec![RecipeCommand::Beacon(beacon)], both.to_vec()].concat()
        );
        assert_eq!(picked.note, None);

        let picked = plan(numbers(4.5, 1.25), &one, &available, Some(other));
        assert_eq!(picked.commands[0], RecipeCommand::Beacon(beacon));

        let same = plan(numbers(4.5, 1.25), &one, &available, Some(beacon));
        assert_eq!(same.commands, both);
        assert_eq!(same.note, None);

        let missing = ["long-beacon".to_string()];
        let unavailable = plan(numbers(4.5, 1.25), &missing, &available, None);
        assert_eq!(unavailable.commands, both);
        assert_eq!(
            unavailable.note.as_deref(),
            Some("Template beacon long-beacon not set: pick the beacon yourself.")
        );

        let several = ["beacon".to_string(), "long-beacon".to_string()];
        let several = plan(numbers(4.5, 1.25), &several, &available, None);
        assert_eq!(several.commands, both);
        assert!(several.note.is_some());
    }

    #[test]
    fn changing_the_assembler_closes_the_list() {
        let mut s = session();
        let candidate = Candidate {
            name: "t".into(),
            beacons: Vec::new(),
            numbers: Ok(numbers(1.0, 1.0)),
        };
        let mut editor = open_with(&mut s, vec![candidate]);
        let other = entity(s.data(), "assembling-machine-2");
        editor.apply(&mut s, RecipeCommand::Assembler(other));
        assert!(editor.picker.is_none());
    }

    #[test]
    fn the_numbers_are_limited() {
        let picked = plan(numbers(5000.0, 2000.0), &[], &[], None);
        assert_eq!(
            picked.commands,
            [
                RecipeCommand::BeaconCount(MAX_BEACONS),
                RecipeCommand::BeaconsPerAssembler(MAX_BEACONS),
            ]
        );
    }

    #[test]
    fn picking_a_template_sets_the_beacon_and_numbers_once() {
        let mut s = session();
        let candidate = |beacons: &[&str]| Candidate {
            name: "t".into(),
            beacons: beacons.iter().map(|b| b.to_string()).collect(),
            numbers: Ok(numbers(6.5, 1.5)),
        };
        let mut editor = open_with(&mut s, vec![candidate(&["beacon"]), candidate(&["long-beacon"])]);
        let beacon = s.data().beacons().get("beacon").copied().unwrap();
        editor.apply(&mut s, RecipeCommand::ApplyTemplate(0));
        let found = node(&s, &editor);
        assert_eq!(found.beacon().map(|b| b.beacon), Some(beacon));
        assert_eq!((found.beacon_count(), found.beacons_per_assembler()), (6.5, 1.5));
        assert!(editor.picker.is_none());
        assert_eq!(editor.note, None);

        // Not available: the beacon stays, a note says so.
        editor.picker = Some(Picker {
            machine: String::new(),
            candidates: vec![candidate(&["long-beacon"])],
        });
        editor.apply(&mut s, RecipeCommand::ApplyTemplate(0));
        assert_eq!(node(&s, &editor).beacon().map(|b| b.beacon), Some(beacon));
        assert!(editor.note.as_deref().unwrap().contains("long-beacon"));
    }
}
