use super::*;
use crate::geometry::{Position, TilePosition};
use crate::plan::PlanDirection;
use crate::snapshot::InserterPrototype;

fn prototype(rotation_speed: f64, bulk: bool) -> InserterPrototype {
    InserterPrototype {
        rotation_speed,
        extension_speed: 0.02,
        bulk,
        pickup_offset: Position::new(0.0, -1.0),
        drop_offset: Position::new(0.0, 1.2),
    }
}

fn near(found: f64, wanted: f64) {
    assert!((found - wanted).abs() < 1e-3, "{found} is not {wanted}");
}

#[test]
fn cycles_and_rates_of_the_vanilla_inserters() {
    assert_eq!(cycle_ticks(0.013), Some(76));
    assert_eq!(cycle_ticks(0.014), Some(70));
    assert_eq!(cycle_ticks(0.04), Some(24));
    assert_eq!(cycle_ticks(0.0), None);
    near(items_per_second(0.013, 1), 0.789);
    near(items_per_second(0.014, 1), 0.857);
    near(items_per_second(0.04, 1), 2.5);
    near(items_per_second(0.04, 2), 5.0);
}

#[test]
fn the_override_beats_the_setting() {
    let normal = prototype(0.04, false);
    let bulk = prototype(0.04, true);
    let sizes = HandSizes { normal: 2, bulk: 4 };
    assert_eq!(hand_size(&normal, sizes, None), 2);
    assert_eq!(hand_size(&bulk, sizes, None), 4);
    assert_eq!(hand_size(&normal, sizes, Some(3)), 3);
    // A save says 0 for "not overridden".
    assert_eq!(hand_size(&normal, sizes, Some(0)), 2);
    assert_eq!(hand_size(&normal, sizes, Some(999)), MAX_HAND_SIZE);
    near(max_rate(&normal, sizes, None), 5.0);
    near(max_rate(&normal, sizes, Some(3)), 7.5);
    near(max_rate(&bulk, sizes, None), 10.0);
}

#[test]
fn pickup_and_drop_turn_with_the_direction() {
    let proto = prototype(0.014, false);
    let tile = TilePosition::new(10, 20);
    let at = |x, y| TilePosition::new(x, y);
    // Pickup is north of the inserter facing north, the drop south of it; turning clockwise.
    assert_eq!(reach(tile, PlanDirection::North, &proto), (at(10, 19), at(10, 21)));
    assert_eq!(reach(tile, PlanDirection::East, &proto), (at(11, 20), at(9, 20)));
    assert_eq!(reach(tile, PlanDirection::South, &proto), (at(10, 21), at(10, 19)));
    assert_eq!(reach(tile, PlanDirection::West, &proto), (at(9, 20), at(11, 20)));

    let long = InserterPrototype {
        pickup_offset: Position::new(0.0, -2.0),
        drop_offset: Position::new(0.0, 2.2),
        ..proto
    };
    assert_eq!(reach(tile, PlanDirection::East, &long), (at(12, 20), at(8, 20)));
}
