use super::*;
use crate::model::{Axis, Repeat};
use crate::testing::{assembler, entity, template};

fn horizontal(period: u32) -> Option<Repeat> {
    Some(Repeat {
        axis: Axis::Horizontal,
        period,
    })
}

/// 3x3 assemblers at x = 0, 3 (y = 0) and a row of 3x3 beacons above (y = -3) and below
/// (y = 3) at the same x.
fn green_circuit(repeat: Option<Repeat>) -> Template {
    let mut entities = vec![
        assembler(1, 0, 0, "electronic-circuit"),
        assembler(2, 3, 0, "electronic-circuit"),
    ];
    for (i, (x, y)) in [(0, -3), (3, -3), (0, 3), (3, 3)].into_iter().enumerate() {
        entities.push(entity(10 + i as u32, "beacon", x, y, (3, 3)));
    }
    template("Green circuit", entities, repeat)
}

#[test]
fn green_circuit_row_shares_beacons_with_its_neighbours() {
    // Beacons reach 3 tiles: a beacon at x..x+3 covers x-3..x+6. The assembler at 0..3 is
    // reached from above by the beacons at x = -3 (copy -1), 0 and 3; the one at x = 6 only
    // touches at 3. The assembler at 3..6 is reached by those at 0, 3 and 6 (copy 1); the one
    // at x = -3 only touches at 3 and x = 9 at 6. That is 3 above + 3 below = 6 each.
    let stats = green_circuit(horizontal(6)).stats().unwrap();
    assert_eq!((stats.crafters, stats.beacons), (2, 4));
    assert_eq!(stats.beacons_per_crafter, 2.0);
    assert_eq!(stats.reach, [(PlanId(1), 6), (PlanId(2), 6)]);
    assert_eq!((stats.reach_min, stats.reach_max), (6, 6));
    assert_eq!(stats.reach_avg, 6.0);
    assert!(stats.unpowered.len() == 2 + 4, "no poles: every machine is unpowered");
    assert!(!stats.poles_connected);
}

#[test]
fn without_a_repeat_the_edges_reach_fewer_beacons() {
    // Three assemblers (x = 0, 3, 6) with beacons above and below each: the outer ones are
    // reached by 2 above + 2 below, the middle one by 3 + 3.
    let mut entities = Vec::new();
    for (i, x) in [0, 3, 6].into_iter().enumerate() {
        let id = i as u32 * 10;
        entities.push(assembler(id + 1, x, 0, "gear"));
        entities.push(entity(id + 2, "beacon", x, -3, (3, 3)));
        entities.push(entity(id + 3, "beacon", x, 3, (3, 3)));
    }
    let stats = template("Row", entities, None).stats().unwrap();
    assert_eq!((stats.reach_min, stats.reach_max), (4, 6));
    assert_eq!(stats.reach, [(PlanId(1), 4), (PlanId(11), 6), (PlanId(21), 4)]);
    assert!((stats.reach_avg - 14.0 / 3.0).abs() < 1e-9);
    assert_eq!(stats.beacons_per_crafter, 2.0);
}

fn pair(beacon: &str, crafter_x: i32) -> Template {
    let entities = vec![entity(1, beacon, 0, 0, (3, 3)), assembler(2, crafter_x, 0, "gear")];
    template("Pair", entities, None)
}

#[test]
fn long_range_beacons_reach_far_crafters() {
    // The crafter starts 15 tiles after the beacon's east edge.
    let far = 3 + 15;
    assert_eq!(pair("long-beacon", far).stats().unwrap().reach, [(PlanId(2), 1)]);
    assert_eq!(pair("beacon", far).stats().unwrap().reach, [(PlanId(2), 0)]);
}

#[test]
fn a_crafter_touching_the_reach_is_not_reached() {
    // Supply 3 around 0..3 ends at x = 6.
    assert_eq!(pair("beacon", 6).stats().unwrap().reach_max, 0);
    assert_eq!(pair("beacon", 5).stats().unwrap().reach_max, 1);
}

#[test]
fn a_substation_powers_within_its_square() {
    // 2x2 substation, centre (1, 1), supply 9: the square spans -8..10.
    let build = |x| {
        let entities = vec![entity(1, "substation", 0, 0, (2, 2)), assembler(2, x, 0, "gear")];
        template("Power", entities, None).stats().unwrap()
    };
    assert!(build(8).unpowered.is_empty());
    assert_eq!(build(12).unpowered, [PlanId(2)]);
    assert!(build(10).unpowered == [PlanId(2)], "touching the square does not count");
    assert!(build(8).poles_connected);
}

#[test]
fn poles_connect_within_the_wire_distance() {
    let pair = |x| {
        let entities = vec![
            entity(1, "substation", 0, 0, (2, 2)),
            entity(2, "substation", x, 0, (2, 2)),
        ];
        template("Poles", entities, None).stats().unwrap()
    };
    assert!(pair(18).poles_connected);
    assert!(!pair(20).poles_connected);
}

#[test]
fn repeating_poles_chain_from_segment_to_segment() {
    let build = |period| {
        let entities = vec![entity(1, "substation", 0, 0, (2, 2))];
        template("Chain", entities, horizontal(period)).stats().unwrap()
    };
    assert!(build(18).poles_connected);
    assert!(!build(20).poles_connected);
}

#[test]
fn nothing_to_power_means_connected() {
    let only_beacons = template("B", vec![entity(1, "long-beacon", 0, 0, (3, 3))], None);
    // A beacon is electric, so without a pole it is not connected.
    assert!(!only_beacons.stats().unwrap().poles_connected);
    let mut unpowered_free = only_beacons;
    unpowered_free.prototypes.get_mut("long-beacon").unwrap().electric = false;
    assert!(unpowered_free.stats().unwrap().poles_connected);
}

#[test]
fn unknown_prototypes_are_counted_and_ignored() {
    let entities = vec![entity(1, "mystery", 0, 0, (1, 1)), assembler(2, 3, 0, "gear")];
    let stats = template("U", entities, None).stats().unwrap();
    assert_eq!((stats.unknown, stats.crafters), (1, 1));
}

#[test]
fn a_period_shorter_than_the_template_overlaps() {
    assert_eq!(green_circuit(horizontal(5)).stats().unwrap_err(), StatsError::Overlap);
    assert_eq!(green_circuit(horizontal(0)).stats().unwrap_err(), StatsError::Overlap);
    assert!(green_circuit(horizontal(6)).stats().is_ok());
    let vertical = Some(Repeat {
        axis: Axis::Vertical,
        period: 8,
    });
    assert_eq!(green_circuit(vertical).stats().unwrap_err(), StatsError::Overlap);
}
