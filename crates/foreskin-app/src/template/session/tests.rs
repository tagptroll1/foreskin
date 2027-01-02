use foreskin_map::geometry::{BoundingBox, Position, TilePosition};
use foreskin_map::plan::{PlanDirection, PlanId};
use foreskin_map::snapshot::{BeaconPrototype, EntityPrototype, PolePrototype};

use super::*;

fn prototype(name: &str, kind: &str) -> EntityPrototype {
    EntityPrototype {
        name: name.into(),
        kind: kind.into(),
        tile_width: 1,
        tile_height: 1,
        collision_box: BoundingBox {
            left_top: Position::new(-0.4, -0.4),
            right_bottom: Position::new(0.4, 0.4),
        },
        map_color: None,
        belt_speed: None,
        inserter: None,
        max_underground_distance: None,
        beacon: None,
        pole: None,
        electric: false,
    }
}

/// Sorted by name, as the snapshot wants.
fn snapshot() -> MapSnapshot {
    let assembler = EntityPrototype {
        electric: true,
        ..prototype("assembling-machine-2", "assembling-machine")
    };
    let beacon = EntityPrototype {
        electric: true,
        beacon: Some(BeaconPrototype {
            supply_area_distance: 3.0,
            module_slots: 2,
            distribution_effectivity: 0.5,
        }),
        ..prototype("beacon", "beacon")
    };
    let pole = EntityPrototype {
        pole: Some(PolePrototype {
            supply_area_distance: 2.5,
            max_wire_distance: 7.5,
        }),
        ..prototype("small-electric-pole", "electric-pole")
    };
    let prototypes = vec![assembler, beacon, pole, prototype("transport-belt", "transport-belt")];
    MapSnapshot::new(Default::default(), Vec::new(), prototypes, Vec::new())
}

fn planned(id: u32, name: &str, x: i32, y: i32, size: u32) -> PlannedEntity {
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

fn add(session: &mut Session, entity: PlannedEntity) {
    let surface = session.plan.surfaces.get_mut(SURFACE).unwrap();
    surface.entities.push(entity);
}

fn drawn() -> Session {
    let mut session = Session::new();
    let assembler = PlannedEntity {
        recipe: Some("copper-cable".into()),
        ..planned(1, "assembling-machine-2", 10, 20, 3)
    };
    add(&mut session, assembler);
    add(&mut session, planned(2, "beacon", 14, 20, 3));
    add(&mut session, planned(3, "small-electric-pole", 9, 22, 1));
    add(&mut session, planned(4, "mystery", 12, 24, 1));
    session
}

#[test]
fn a_template_is_normalized_and_gets_the_facts_of_the_map() {
    let mut session = drawn();
    session.name = "Cables".into();
    let repeat = Repeat {
        axis: Axis::Vertical,
        period: 7,
    };
    session.repeat = Some(repeat);
    let template = session.to_template(&snapshot());

    assert_eq!(template.name, "Cables");
    assert_eq!(template.repeat, Some(repeat));
    // The pole at x 9 and the machine at y 20 are the top left.
    let positions: Vec<TilePosition> = template.entities.iter().map(|entity| entity.position).collect();
    assert_eq!(positions[0], TilePosition::new(1, 0));
    assert_eq!(positions[1], TilePosition::new(5, 0));
    assert_eq!(positions[2], TilePosition::new(0, 2));
    assert_eq!(positions[3], TilePosition::new(3, 4));
    assert_eq!(template.entities[0].recipe.as_deref(), Some("copper-cable"));

    let beacon = &template.prototypes["beacon"];
    assert_eq!(beacon.kind, "beacon");
    assert!(beacon.electric);
    assert_eq!(beacon.beacon_supply_distance, Some(3.0));
    assert_eq!(beacon.module_slots, Some(2));
    let pole = &template.prototypes["small-electric-pole"];
    assert_eq!(
        (pole.pole_supply_distance, pole.pole_wire_distance),
        (Some(2.5), Some(7.5))
    );
    assert!(!pole.electric);
    assert_eq!(template.prototypes["assembling-machine-2"].kind, "assembling-machine");
    // What the map does not know has no facts.
    assert_eq!(template.prototypes.len(), 3);
    // The scratch plan itself is not moved.
    assert_eq!(session.entities()[0].position, TilePosition::new(10, 20));
}

#[test]
fn saving_and_loading_give_back_the_entities() {
    let dir = tempfile::tempdir().unwrap();
    let library = Library::new(dir.path());
    let mut session = drawn();
    session.name = "Cables".into();
    session.save(&library, &snapshot()).unwrap();
    assert_eq!(session.stem(), Some("cables"));

    let saved = library.load("cables").unwrap();
    let mut loaded = Session::new();
    loaded.load("cables", saved.clone());
    assert_eq!(loaded.entities(), saved.entities.as_slice());
    assert_eq!(loaded.name, "Cables");
    assert!(!loaded.is_dirty());
    // Saved normalized, so shown there.
    assert_eq!(loaded.entities()[0].position, TilePosition::new(1, 0));
    assert_eq!(loaded.to_template(&snapshot()), saved);

    // An opened template is saved over its own file.
    loaded.name = "Cables 2".into();
    loaded.save(&library, &snapshot()).unwrap();
    let all = library.list().unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].stem, "cables");
    assert_eq!(all[0].template.name, "Cables 2");
}

#[test]
fn dirty_tracking_and_the_discard_question() {
    let dir = tempfile::tempdir().unwrap();
    let library = Library::new(dir.path());
    let mut session = Session::new();
    assert!(!session.is_dirty());
    assert_eq!(session.name, NEW_NAME);

    add(&mut session, planned(1, "beacon", 0, 0, 3));
    assert!(session.is_dirty());
    session.save(&library, &snapshot()).unwrap();
    assert!(!session.is_dirty());

    session.name = "Changed".into();
    assert!(session.is_dirty());
    session.name = NEW_NAME.into();
    assert!(!session.is_dirty());

    session.set_repeating(true);
    assert!(session.is_dirty());

    let change = Change::Open {
        stem: "other".into(),
        template: Template::default(),
    };
    assert_eq!(session.request(change), None);
    assert_eq!(session.question().as_deref(), Some("Discard changes to New template?"));
    assert_eq!(session.answer(false), None);
    assert_eq!(session.question(), None);
    assert!(session.is_dirty());

    assert_eq!(session.request(Change::Close), None);
    assert_eq!(session.answer(true), Some(Change::Close));

    session.save(&library, &snapshot()).unwrap();
    assert_eq!(session.request(Change::New), Some(Change::New));
    assert_eq!(session.question(), None);
}

#[test]
fn reverting_goes_back_to_the_loaded_template() {
    let mut template = drawn().to_template(&snapshot());
    template.name = "Cables".into();
    let mut session = Session::new();
    session.load("cables", template.clone());

    session.name = "Changed".into();
    session.set_repeating(true);
    add(&mut session, planned(9, "beacon", 30, 30, 3));
    session.revert();

    assert_eq!(session.name, "Cables");
    assert_eq!(session.repeat, template.repeat);
    assert_eq!(session.entities(), template.entities.as_slice());
    assert!(!session.is_dirty());
    assert_eq!(session.stem(), Some("cables"));
}

#[test]
fn reverting_a_never_saved_template_empties_it() {
    let mut session = drawn();
    session.name = "Changed".into();
    session.revert();

    assert!(session.entities().is_empty());
    assert_eq!(session.name, NEW_NAME);
    assert_eq!(session.stem(), None);
    assert!(!session.is_dirty());
}

#[test]
fn repeat_controls_use_the_default_period() {
    let mut session = drawn();
    // The footprints span x 9..17 and y 20..25.
    session.set_repeating(true);
    assert_eq!(session.repeat.map(|r| (r.axis, r.period)), Some((Axis::Horizontal, 8)));
    session.set_axis(Axis::Vertical);
    assert_eq!(session.repeat.map(|r| (r.axis, r.period)), Some((Axis::Vertical, 5)));
    session.set_period(5000);
    assert_eq!(session.repeat.map(|r| r.period), Some(MAX_PERIOD));
    session.set_period(0);
    assert_eq!(session.repeat.map(|r| r.period), Some(1));
    session.set_repeating(false);
    assert_eq!(session.repeat, None);

    let mut empty = Session::new();
    empty.set_repeating(true);
    assert_eq!(empty.repeat.map(|r| r.period), Some(1));
}
