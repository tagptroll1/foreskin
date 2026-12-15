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

#[test]
fn a_huge_period_does_not_wrap_to_the_other_side() {
    let far = Some(Repeat {
        axis: Axis::Horizontal,
        period: 3_000_000_000,
    });
    let entries = tool(&template(["gear"; 2], far)).entries(TilePosition::new(0, 0), 2);
    assert!(entries.iter().all(|e| e.position.x >= 0));
}
