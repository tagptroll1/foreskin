use foreskin_data::model::{EnergySource, Entity, Module};

use super::*;
use crate::nodes::RateType;
use crate::quality::{BeaconQualityPair, ModuleQualityPair};
use crate::test_util::{BuiltData, GraphBuilder, NodeSpec};

struct Setup {
    built: BuiltData,
    ids: Vec<NodeId>,
    module: ModuleQualityPair,
    other: ModuleQualityPair,
    beacon: BeaconQualityPair,
}

/// A supplier and two recipe nodes of 2.5 and 1.2 machines. The first has two `module` and one
/// `other` in the machines, a beacon x1.5 with two `other`; the second has one `module`.
fn setup() -> Setup {
    let mut builder = GraphBuilder::new();
    let ore = builder.add(NodeSpec::supply("Ore"));
    let a = builder.add(NodeSpec::recipe(Some("a")).input("Ore", 1.0).output("Plate", 1.0));
    let b = builder.add(NodeSpec::recipe(Some("b")).input("Ore", 1.0).output("Gear", 1.0));
    builder.link(&[ore, a]);
    builder.link(&[ore, b]);
    let mut built = builder.build();

    let quality = built.ctx.quality;
    let data = &mut built.ctx.data;
    let module = ModuleQualityPair::new(data.insert_module(Module::new("speed", "Speed")), quality);
    let other = ModuleQualityPair::new(data.insert_module(Module::new("prod", "Prod")), quality);
    let beacon = data.insert_entity(Entity::new_beacon("beacon", "Beacon", EnergySource::Electric));
    let beacon = BeaconQualityPair::new(beacon, quality);

    let (a, b) = (built.node(a), built.node(b));
    built
        .graph
        .edit_recipe(&built.ctx.data, a, |node| {
            node.assembler_modules_mut().extend([module, module, other]);
            node.set_beacon(Some(beacon));
            node.set_beacon_count(1.5);
            node.beacon_modules_mut().extend([other, other]);
        })
        .unwrap();
    built
        .graph
        .edit_recipe(&built.ctx.data, b, |node| node.assembler_modules_mut().push(module))
        .unwrap();
    for (id, machines) in [(a, 2.5), (b, 1.2)] {
        built.graph.set_rate_type(&built.ctx.data, id, RateType::Manual);
        built.graph.set_desired_set_value(&built.ctx.data, id, machines);
    }
    let _ = built.graph.optimize(&built.ctx.data);
    let ids = vec![built.node(ore), a, b];
    Setup {
        built,
        ids,
        module,
        other,
        beacon,
    }
}

fn counts(entries: &[Entry]) -> Vec<(&str, f64)> {
    entries.iter().map(|e| (e.name.as_str(), e.count)).collect()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn fractional_counts_without_rounding() {
    let s = setup();
    let (graph, data) = (&s.built.graph, &s.built.ctx.data);
    assert!(close(graph.actual_set_value(data, s.ids[1]), 2.5));
    let summary = summarize_selection(graph, data, &s.ids, false);

    assert_eq!(summary.recipe_nodes, 2);
    assert_eq!(summary.machines.len(), 1);
    assert!(close(summary.machines[0].count, 3.7));
    // Speed: 2 x 2.5 + 1 x 1.2, Prod: 2.5.
    let modules = counts(&summary.modules);
    assert_eq!(modules[0].0, "Speed");
    assert!(close(modules[0].1, 6.2));
    assert_eq!(modules[1].0, "Prod");
    assert!(close(modules[1].1, 2.5));
    // 2.5 machines x 1.5 beacons, each with two Prod.
    assert_eq!(summary.beacons.len(), 1);
    assert_eq!(summary.beacons[0].icon, EntryIcon::Beacon(s.beacon));
    assert!(close(summary.beacons[0].count, 3.75));
    assert_eq!(summary.beacon_modules.len(), 1);
    assert_eq!(summary.beacon_modules[0].icon, EntryIcon::Module(s.other));
    assert!(close(summary.beacon_modules[0].count, 7.5));
    assert_eq!(summary.modules[0].icon, EntryIcon::Module(s.module));
}

#[test]
fn rounding_rounds_machines_and_beacons_up_per_node() {
    let s = setup();
    let summary = summarize_selection(&s.built.graph, &s.built.ctx.data, &s.ids, true);

    // 3 + 2 machines.
    assert_eq!(summary.machines[0].count, 5.0);
    // Speed: 2 x 3 + 1 x 2, Prod: 3.
    assert_eq!(counts(&summary.modules), [("Speed", 8.0), ("Prod", 3.0)]);
    // ceil(3 x 1.5) = 5 beacons, with 2 Prod each.
    assert_eq!(summary.beacons[0].count, 5.0);
    assert_eq!(counts(&summary.beacon_modules), [("Prod", 10.0)]);
}

#[test]
fn only_the_given_recipe_nodes_count() {
    let s = setup();
    let (graph, data) = (&s.built.graph, &s.built.ctx.data);
    let one = summarize_selection(graph, data, &s.ids[2..], true);
    assert_eq!(one.recipe_nodes, 1);
    assert_eq!(one.machines[0].count, 2.0);
    assert_eq!(counts(&one.modules), [("Speed", 2.0)]);
    assert!(one.beacons.is_empty());
    assert!(one.beacon_modules.is_empty());

    let none = summarize_selection(graph, data, &s.ids[..1], true);
    assert!(none.is_empty());
    assert!(none.machines.is_empty());
}

#[test]
fn power_is_summed_from_the_recipe_totals() {
    let s = setup();
    let (graph, data) = (&s.built.graph, &s.built.ctx.data);
    let summary = summarize_selection(graph, data, &s.ids, false);
    let (mut machines, mut beacons, mut production) = (0.0, 0.0, 0.0);
    for &id in &s.ids[1..] {
        let figures = graph.recipe_totals(data, id).unwrap();
        machines += figures.assembler_electrical_consumption;
        beacons += figures.beacon_electrical_consumption;
        production += figures.generator_electrical_production;
    }
    assert!(close(summary.power.machines, machines));
    assert!(close(summary.power.beacons, beacons));
    assert!(close(summary.power.consumption(), machines + beacons));
    assert!(close(summary.power.production, production));
}

#[test]
fn power_labels() {
    let power = Power {
        machines: 1000.0,
        beacons: 500.0,
        production: 0.0,
    };
    assert_eq!(power.machines_label(), "Machines: 1 KW");
    assert_eq!(power.beacons_label(), "Beacons: 500 W");
    assert_eq!(power.consumption_label(), "Total consumption: 1.5 KW");
    assert_eq!(power.production_label(), None);
    let power = Power {
        production: 2.5e6,
        ..power
    };
    assert_eq!(power.production_label().as_deref(), Some("Production: 2.5 MW"));
}

#[test]
fn entries_sort_by_count_then_name() {
    let mut tally = Tally::new();
    let s = setup();
    let data = &s.built.ctx.data;
    tally.add(s.other, 2.0);
    tally.add(s.module, 2.0);
    tally.add(s.other, 1.0);
    let entries = tally.entries(EntryIcon::Module, |pair| pair.friendly_name(data));
    assert_eq!(counts(&entries), [("Prod", 3.0), ("Speed", 2.0)]);

    let mut tally = Tally::new();
    tally.add(s.other, 2.0);
    tally.add(s.module, 2.0);
    let entries = tally.entries(EntryIcon::Module, |pair| pair.friendly_name(data));
    assert_eq!(counts(&entries), [("Prod", 2.0), ("Speed", 2.0)]);
}
