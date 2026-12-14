use foreskin_map::geometry::TilePosition;
use foreskin_map::plan::{PlanDirection, PlanId};
use foreskin_template::Axis;

use super::*;

fn stats() -> Stats {
    Stats {
        crafters: 2,
        beacons: 3,
        poles: 1,
        beacons_per_crafter: 1.5,
        reach_avg: 2.0 + 1.0 / 3.0,
        reach_min: 2,
        reach_max: 4,
        reach: vec![(PlanId(1), 2), (PlanId(2), 4)],
        unpowered: Vec::new(),
        poles_connected: true,
        unknown: 0,
    }
}

fn text(lines: &[Line]) -> Vec<&str> {
    lines.iter().map(|line| line.text.as_str()).collect()
}

#[test]
fn lines_use_two_decimals_and_the_machine_name() {
    let lines = lines(&Ok(stats()), true, Some("Assembling machine 3"));
    assert_eq!(
        text(&lines),
        [
            "Assembling machine 3: 2",
            "Beacons: 3 (1.50 per machine)",
            "Beacons reaching each machine: 2.33 (min 2, max 4)",
            "Poles: 1",
            "Unpowered: 0",
            "Poles reach next segment: yes",
        ]
    );
    assert!(lines.iter().all(|line| !line.alert));
}

#[test]
fn mixed_machines_unpowered_and_unknown_are_called_out() {
    let stats = Stats {
        unpowered: vec![PlanId(1)],
        poles_connected: false,
        unknown: 2,
        ..stats()
    };
    let lines = lines(&Ok(stats), false, None);
    assert_eq!(lines[0].text, "Crafting machines: 2");
    assert_eq!(lines[4].text, "Unpowered: 1");
    assert!(lines[4].alert);
    assert_eq!(lines[5].text, "Poles connected: no");
    assert!(lines[5].alert);
    assert_eq!(lines[6].text, "Unknown buildings: 2");
    assert_eq!(lines[6].hover, Some("Not on the loaded map's prototypes"));
}

#[test]
fn overlap_shows_only_the_error() {
    let lines = lines(&Err(StatsError::Overlap), true, None);
    assert_eq!(lines.len(), 1);
    assert_eq!(
        lines[0].text,
        "Segments overlap: the period is shorter than the template"
    );
    assert!(lines[0].alert);
}

fn entity(id: u32, x: i32) -> PlannedEntity {
    PlannedEntity {
        id: PlanId(id),
        name: "assembling-machine-2".into(),
        position: TilePosition::new(x, 0),
        direction: PlanDirection::North,
        recipe: None,
        size: (3, 3),
        settings: None,
    }
}

#[test]
fn stats_are_worked_out_only_after_a_change() {
    let mut cache = StatsCache::default();
    let mut entities = vec![entity(1, 0)];
    let build = |entities: &[PlannedEntity], repeat| Template {
        entities: entities.to_vec(),
        repeat,
        ..Template::default()
    };

    assert!(cache.update(&entities, None, || build(&entities, None)));
    assert_eq!(cache.computed, 1);
    // Frames without a change.
    for _ in 0..3 {
        assert!(!cache.update(&entities, None, || unreachable!("no change")));
    }
    assert_eq!(cache.computed, 1);

    // A moved entity, then the repeat.
    entities[0].position = TilePosition::new(1, 0);
    assert!(cache.update(&entities, None, || build(&entities, None)));
    let repeat = Some(Repeat {
        axis: Axis::Horizontal,
        period: 3,
    });
    assert!(cache.update(&entities, repeat, || build(&entities, repeat)));
    assert_eq!(cache.computed, 3);
    assert!(!cache.update(&entities, repeat, || unreachable!("no change")));
    assert!(cache.result.is_some());
}

#[test]
fn needs_update_compares_content_and_repeat() {
    let entities = vec![entity(1, 0)];
    let last = Some((entities.as_slice(), None));
    assert!(needs_update(None, &entities, None));
    assert!(!needs_update(last, &entities, None));
    assert!(needs_update(last, &[], None));
    let repeat = Some(Repeat {
        axis: Axis::Vertical,
        period: 3,
    });
    assert!(needs_update(last, &entities, repeat));
}
