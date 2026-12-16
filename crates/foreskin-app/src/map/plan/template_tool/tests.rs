use std::collections::BTreeMap;

use foreskin_map::plan::PlanDirection;
use foreskin_template::{Axis, PrototypeFacts};

use super::*;

const SITE: Site<'static> = Site {
    surface: "nauvis",
    map: None,
};

fn entity(name: &str, x: i32, y: i32, size: u32, recipe: Option<&str>) -> PlannedEntity {
    PlannedEntity {
        id: PlanId(1),
        name: name.into(),
        position: TilePosition::new(x, y),
        direction: PlanDirection::East,
        recipe: recipe.map(String::from),
        size: (size, size),
        settings: None,
    }
}

fn template(recipes: [&str; 2], repeat: Option<Repeat>) -> Template {
    let facts = |kind: &str| PrototypeFacts {
        kind: kind.into(),
        ..PrototypeFacts::default()
    };
    let mut prototypes = BTreeMap::new();
    prototypes.insert("assembling-machine-2".to_string(), facts("assembling-machine"));
    prototypes.insert("transport-belt".to_string(), facts("transport-belt"));
    Template {
        name: "Gears".into(),
        entities: vec![
            entity("assembling-machine-2", 0, 0, 3, Some(recipes[0])),
            entity("assembling-machine-2", 0, 3, 3, Some(recipes[1])),
            entity("transport-belt", 3, 0, 1, None),
        ],
        prototypes,
        repeat,
    }
}

fn horizontal() -> Option<Repeat> {
    Some(Repeat {
        axis: Axis::Horizontal,
        period: 4,
    })
}

fn tool(template: &Template) -> TemplateTool {
    TemplateTool::new(template, RecipeIo::default())
}

fn armed(template: &Template, copies: u32) -> Planner {
    let mut planner = Planner::default();
    planner.set_surface("nauvis");
    planner.arm_template(template, None);
    planner.templates.copies = copies;
    planner
}

fn edit(plan: &mut Plan) -> Edit<'_> {
    Edit {
        plan,
        site: SITE,
        save: None,
    }
}

fn point() -> Position {
    Position::new(0.5, 0.5)
}

#[test]
fn copies_sit_a_period_apart_along_the_axis() {
    let same = template(["gear"; 2], horizontal());
    let entries = tool(&same).entries(TilePosition::new(10, 20), 3);
    let xs: Vec<i32> = entries.iter().map(|e| e.position.x).collect();
    let ys: Vec<i32> = entries.iter().map(|e| e.position.y).collect();
    assert_eq!(xs, [10, 10, 13, 14, 14, 17, 18, 18, 21]);
    assert_eq!(ys, [20, 23, 20, 20, 23, 20, 20, 23, 20]);
    assert!(entries.iter().all(|e| e.direction == PlanDirection::East));
    assert_eq!(entries[0].recipe.as_deref(), Some("gear"));

    let vertical = Some(Repeat {
        axis: Axis::Vertical,
        period: 6,
    });
    let made = tool(&template(["gear"; 2], vertical));
    let entries = made.entries(TilePosition::new(0, 0), 3);
    let ys: Vec<i32> = entries.iter().map(|e| e.position.y).collect();
    assert_eq!(ys, [0, 3, 0, 6, 9, 6, 12, 15, 12]);
    assert!(entries.iter().all(|e| e.position.x == 0 || e.position.x == 3));
}

#[test]
fn a_template_without_repeat_is_placed_once() {
    let single = template(["gear"; 2], None);
    assert_eq!(tool(&single).entries(TilePosition::new(0, 0), 5).len(), 3);
    let mut planner = armed(&single, 5);
    let mut plan = Plan::default();
    assert!(planner.click(&mut edit(&mut plan), point(), false));
    assert_eq!(plan.entities("nauvis").len(), 3);
}

#[test]
fn one_collision_refuses_everything() {
    let same = template(["gear"; 2], horizontal());
    let mut plan = Plan::default();
    // Where the belt of copy 2 would be.
    let blocker = NewEntity {
        name: "transport-belt".into(),
        size: (1, 1),
        position: TilePosition::new(11, 0),
        direction: PlanDirection::North,
        recipe: None,
        settings: None,
    };
    plan.place(SITE, blocker).unwrap();
    let before = plan.clone();
    let mut planner = armed(&same, 3);
    assert!(!planner.click(&mut edit(&mut plan), point(), false));
    assert_eq!(plan, before);
    assert!(planner.status.is_some());
    assert!(matches!(planner.tool, Tool::PlaceTemplate(_)));
}

#[test]
fn uniform_crafters_become_a_block_named_after_the_template() {
    let same = template(["gear"; 2], horizontal());
    let mut planner = armed(&same, 3);
    let mut plan = Plan::default();
    assert!(planner.click(&mut edit(&mut plan), point(), false));
    assert_eq!(plan.entities("nauvis").len(), 9);
    let blocks = plan.blocks("nauvis");
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].name, "Gears");
    assert_eq!(blocks[0].members.len(), 6);
    assert_eq!(blocks[0].recipe.as_deref(), Some("gear"));
    assert_eq!(planner.status, None);
}

#[test]
fn mixed_crafters_make_no_block() {
    let mixed = template(["gear", "cable"], horizontal());
    let mut planner = armed(&mixed, 2);
    let mut plan = Plan::default();
    assert!(planner.click(&mut edit(&mut plan), point(), false));
    assert_eq!(plan.entities("nauvis").len(), 6);
    assert!(plan.blocks("nauvis").is_empty());
    let note = "Placed Gears x 2; machines or recipes differ, so no block was made.";
    assert_eq!(planner.status.as_deref(), Some(note));
}

#[test]
fn a_template_without_machines_says_so_instead_of_machines_differ() {
    let mut belts = template(["gear"; 2], horizontal());
    belts.entities.retain(|e| e.name == "transport-belt");
    let mut planner = armed(&belts, 2);
    let mut plan = Plan::default();
    assert!(planner.click(&mut edit(&mut plan), point(), false));
    assert!(plan.blocks("nauvis").is_empty());
    let note = "Placed Gears x 2; it has no machines, so no block was made.";
    assert_eq!(planner.status.as_deref(), Some(note));
}

fn positions(entries: &[NewEntity]) -> Vec<(i32, i32)> {
    entries.iter().map(|e| (e.position.x, e.position.y)).collect()
}

#[test]
fn r_turns_the_parts_and_swaps_the_repeat_axis() {
    let same = template(["gear"; 2], horizontal());
    let mut planner = armed(&same, 2);
    assert!(planner.turn_copy(false));
    let Tool::PlaceTemplate(held) = &planner.tool else {
        panic!("template not in hand");
    };
    // 4 wide, 6 tall: a quarter turn makes it 6 wide; the belt (3, 0) goes to (5, 3), facing south.
    assert_eq!(
        positions(&held.entries(TilePosition::new(0, 0), 1)),
        [(3, 0), (0, 0), (5, 3)]
    );
    assert_eq!(
        held.entries(TilePosition::new(0, 0), 1)[2].direction,
        PlanDirection::South
    );
    assert_eq!(held.repeat.map(|r| (r.axis, r.period)), Some((Axis::Vertical, 4)));
    // The preview uses the turned parts too, and so does the placement.
    let mut plan = Plan::default();
    let ghosts = planner.template_ghost(&plan, SITE, point()).unwrap().0;
    assert_eq!(ghosts.len(), 6);
    assert_eq!(ghosts[3].position.y, 4);
    assert!(planner.click(&mut edit(&mut plan), point(), false));
    assert_eq!(plan.entities("nauvis")[2].position, TilePosition::new(5, 3));

    // Shift+R turns back, swapping the axis back.
    assert!(planner.turn_copy(true));
    let Tool::PlaceTemplate(held) = &planner.tool else {
        panic!("template not in hand");
    };
    assert_eq!(held.repeat.map(|r| r.axis), Some(Axis::Horizontal));
    assert_eq!(held.parts, tool(&same).parts);
}

#[test]
fn f_and_g_flip_the_parts_and_the_tool_stays_in_hand() {
    let same = template(["gear"; 2], None);
    let mut planner = armed(&same, 1);
    assert!(planner.flip_copy(true));
    let Tool::PlaceTemplate(held) = &planner.tool else {
        panic!("template not in hand");
    };
    let flipped = held.entries(TilePosition::new(0, 0), 1);
    assert_eq!(positions(&flipped), [(1, 0), (1, 3), (0, 0)]);
    assert_eq!(flipped[2].direction, PlanDirection::West);
    assert!(planner.flip_copy(false));
    let Tool::PlaceTemplate(held) = &planner.tool else {
        panic!("template not in hand");
    };
    assert_eq!(
        positions(&held.entries(TilePosition::new(0, 0), 1)),
        [(1, 3), (1, 0), (0, 5)]
    );

    let mut plan = Plan::default();
    assert!(planner.click(&mut edit(&mut plan), point(), false));
    assert!(matches!(planner.tool, Tool::PlaceTemplate(_)));
    // Still in hand: a second click is blocked by the first placement, not ignored.
    assert!(!planner.click(&mut edit(&mut plan), point(), false));
    assert!(planner.status.is_some());
    assert!(matches!(planner.tool, Tool::PlaceTemplate(_)));
    planner.escape();
    assert_eq!(planner.tool, Tool::Select);
}

fn snapshot() -> foreskin_map::snapshot::MapSnapshot {
    use foreskin_map::geometry::BoundingBox;
    use foreskin_map::snapshot::EntityPrototype;
    let prototype = |name: &str, kind: &str, size: u32| EntityPrototype {
        name: name.into(),
        kind: kind.into(),
        tile_width: size,
        tile_height: size,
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
    };
    let prototypes = vec![
        prototype("assembling-machine-2", "assembling-machine", 3),
        prototype("transport-belt", "transport-belt", 1),
    ];
    foreskin_map::snapshot::MapSnapshot::new(Default::default(), Vec::new(), prototypes, Vec::new())
}

#[test]
fn save_as_template_writes_the_copy_as_turned_and_refreshes_the_list() {
    let source = template(["gear"; 2], horizontal());
    let mut parts = tool(&source).parts;
    parts.truncate(1);
    parts.push(tool(&source).parts[2].clone());
    let mut planner = Planner::default();
    planner.set_surface("nauvis");
    planner.tool = Tool::Paste(Box::new(Clipboard::from_entries(&parts).unwrap()));
    assert!(planner.turn_copy(false));
    planner.templates.stale = false;

    let dir = tempfile::tempdir().unwrap();
    let library = Library::new(dir.path());
    let stem = planner.save_copy_as_template(&library, &snapshot()).unwrap();
    assert!(planner.templates.stale);
    assert!(matches!(planner.tool, Tool::Paste(_)));

    let saved = library.load(&stem).unwrap();
    assert_eq!(saved.name, "Blueprint");
    assert_eq!(saved.repeat, None);
    let found: Vec<_> = saved
        .entities
        .iter()
        .map(|e| (e.name.as_str(), e.position.x, e.position.y, e.direction))
        .collect();
    // The belt of a 3 tall copy turned a quarter: (3, 0) east becomes (2, 3) south.
    let machine = ("assembling-machine-2", 0, 0, PlanDirection::South);
    assert_eq!(found, [machine, ("transport-belt", 2, 3, PlanDirection::South)]);
    assert!(saved.prototypes.contains_key("assembling-machine-2"));

    // A second save is a new file; the name field is used.
    planner.templates.blueprint_name = "Mine".into();
    let second = planner.save_copy_as_template(&library, &snapshot()).unwrap();
    assert_ne!(second, stem);
    assert_eq!(library.load(&second).unwrap().name, "Mine");
}

#[test]
fn a_failed_save_goes_to_the_status_line_and_keeps_the_copy() {
    let mut planner = Planner::default();
    planner.set_surface("nauvis");
    let parts = tool(&template(["gear"; 2], None)).parts;
    planner.tool = Tool::Paste(Box::new(Clipboard::from_entries(&parts).unwrap()));
    let dir = tempfile::tempdir().unwrap();
    let blocked = dir.path().join("file");
    std::fs::write(&blocked, "x").unwrap();
    let library = Library::new(blocked.join("under"));
    assert_eq!(planner.save_copy_as_template(&library, &snapshot()), None);
    assert!(planner.status.is_some());
    assert!(matches!(planner.tool, Tool::Paste(_)));
}

#[test]
fn a_huge_period_does_not_wrap_to_the_other_side() {
    let far = Some(Repeat {
        axis: Axis::Horizontal,
        period: 3_000_000_000,
    });
    let entries = tool(&template(["gear"; 2], far)).entries(TilePosition::new(0, 0), 2);
    assert!(entries.iter().all(|e| e.position.x >= 0));
}
