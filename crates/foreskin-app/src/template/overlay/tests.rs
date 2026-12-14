use std::collections::BTreeMap;

use foreskin_map::geometry::TilePosition;
use foreskin_map::plan::{PlanDirection, PlannedEntity};
use foreskin_template::PrototypeFacts;

use super::*;

fn entity(id: u32, name: &str, x: i32, y: i32, size: u32) -> PlannedEntity {
    PlannedEntity {
        id: PlanId(id),
        name: name.into(),
        position: TilePosition::new(x, y),
        direction: PlanDirection::North,
        recipe: None,
        size: (size, size),
        settings: None,
    }
}

fn template(repeat: Option<Repeat>) -> Template {
    let facts = |kind: &str| PrototypeFacts {
        kind: kind.into(),
        electric: true,
        ..PrototypeFacts::default()
    };
    let prototypes = BTreeMap::from([
        ("assembling-machine-2".to_string(), facts("assembling-machine")),
        (
            "beacon".to_string(),
            PrototypeFacts {
                beacon_supply_distance: Some(3.0),
                ..facts("beacon")
            },
        ),
        (
            "pole".to_string(),
            PrototypeFacts {
                electric: false,
                pole_supply_distance: Some(2.5),
                pole_wire_distance: Some(7.5),
                ..facts("electric-pole")
            },
        ),
    ]);
    Template {
        name: "t".into(),
        entities: vec![
            entity(1, "assembling-machine-2", 0, 0, 3),
            entity(2, "beacon", 3, 0, 3),
            entity(3, "pole", 0, 3, 1),
        ],
        prototypes,
        repeat,
    }
}

#[test]
fn ghost_copies_sit_one_period_either_side() {
    let horizontal = Repeat {
        axis: Axis::Horizontal,
        period: 6,
    };
    let vertical = Repeat {
        axis: Axis::Vertical,
        period: 4,
    };
    assert_eq!(ghost_offsets(horizontal), [(-6, 0), (6, 0)]);
    assert_eq!(ghost_offsets(vertical), [(0, -4), (0, 4)]);
}

#[test]
fn boundaries_mark_start_and_end_of_the_segment() {
    let repeat = Repeat {
        axis: Axis::Horizontal,
        period: 6,
    };
    let lines = boundaries(&template(Some(repeat)), repeat);
    assert_eq!(lines.len(), 2);
    assert_eq!((lines[0].0.0, lines[0].1.0), (0.0, 0.0));
    assert_eq!((lines[1].0.0, lines[1].1.0), (6.0, 6.0));

    let repeat = Repeat {
        axis: Axis::Vertical,
        period: 5,
    };
    let lines = boundaries(&template(Some(repeat)), repeat);
    assert_eq!((lines[0].0.1, lines[1].0.1), (0.0, 5.0));
    assert!(boundaries(&Template::default(), repeat).is_empty());
}

#[test]
fn neighbour_beacons_are_part_of_the_overlay() {
    let repeat = Repeat {
        axis: Axis::Horizontal,
        period: 6,
    };
    let template = template(Some(repeat));
    let stats = template.stats().expect("no overlap");
    let overlay = Overlay::build(&template, &stats);
    let copies: Vec<i32> = overlay.beacons.iter().map(|beacon| beacon.copy).collect();
    assert_eq!(copies, [-1, 0, 1]);
    // The reach is the facts' distance around the footprint.
    let own = &overlay.beacons[1];
    assert_eq!((own.reach.min_x, own.reach.max_x), (0.0, 9.0));
    assert_eq!(overlay.counts.len(), 1);
    assert_eq!(overlay.counts[0].1, stats.reach[0].1);
    assert_eq!(overlay.supplies.len(), 3);
    assert_eq!(overlay.boundaries.len(), 2);

    let single = Template {
        repeat: None,
        ..template
    };
    let stats = single.stats().expect("no overlap");
    let overlay = Overlay::build(&single, &stats);
    assert_eq!(overlay.beacons.len(), 1);
    assert!(overlay.boundaries.is_empty());
}
