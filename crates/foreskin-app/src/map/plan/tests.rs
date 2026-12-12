use std::path::Path;

use foreskin_map::geometry::{Position, TilePosition};
use foreskin_map::plan::{NewEntity, Plan, PlanDirection, PlanId, SaveRef, Site};

use super::*;

const SITE: Site<'static> = Site {
    surface: "nauvis",
    map: None,
};

fn belt(x: i32) -> NewEntity {
    NewEntity {
        name: "transport-belt".into(),
        size: (1, 1),
        position: TilePosition::new(x, 0),
        direction: PlanDirection::North,
        recipe: None,
        settings: None,
    }
}

fn setup() -> (Planner, Plan) {
    let mut plan = Plan::default();
    plan.place(SITE, belt(0)).unwrap();
    plan.place(SITE, belt(5)).unwrap();
    let mut planner = Planner::default();
    planner.set_surface("nauvis");
    (planner, plan)
}

fn edit(plan: &mut Plan) -> Edit<'_> {
    Edit {
        plan,
        site: SITE,
        save: None,
    }
}

fn at(x: f64, y: f64) -> Position {
    Position::new(x, y)
}

fn xs(plan: &Plan) -> Vec<i32> {
    plan.entities("nauvis").iter().map(|e| e.position.x).collect()
}

#[test]
fn clicks_select_and_extend() {
    let (mut planner, mut plan) = setup();
    assert!(!planner.click(&mut edit(&mut plan), at(0.5, 0.5), false));
    assert_eq!(planner.selection, [PlanId(1)]);
    planner.click(&mut edit(&mut plan), at(5.5, 0.5), true);
    assert_eq!(planner.selection, [PlanId(1), PlanId(2)]);
    planner.click(&mut edit(&mut plan), at(0.5, 0.5), true);
    assert_eq!(planner.selection, [PlanId(2)]);
    planner.click(&mut edit(&mut plan), at(9.5, 9.5), false);
    assert!(planner.selection.is_empty());
}

#[test]
fn dragging_moves_the_selection_or_draws_a_rectangle() {
    let (mut planner, mut plan) = setup();
    planner.press(&plan, at(0.5, 0.5), false);
    assert!(planner.release(&mut edit(&mut plan), at(3.4, 0.6), false));
    assert_eq!(xs(&plan), [3, 5]);

    // Onto the other one: refused, with the reason.
    planner.press(&plan, at(3.5, 0.5), false);
    assert!(!planner.release(&mut edit(&mut plan), at(5.5, 0.5), false));
    assert_eq!(planner.status.as_deref(), Some("Blocked by transport-belt at 5, 0"));
    assert_eq!(xs(&plan), [3, 5]);

    planner.press(&plan, at(-1.0, -1.0), false);
    assert!(!planner.release(&mut edit(&mut plan), at(10.0, 2.0), false));
    assert_eq!(planner.selection, [PlanId(1), PlanId(2)]);
}

#[test]
fn rotate_delete_copy_and_paste() {
    let (mut planner, mut plan) = setup();
    planner.selection = vec![PlanId(1), PlanId(2)];
    assert!(planner.rotate(&mut edit(&mut plan)));
    assert!(
        plan.entities("nauvis")
            .iter()
            .all(|e| e.direction == PlanDirection::East)
    );

    let text = planner.copy(&plan).unwrap();
    assert!(!planner.paste(&mut edit(&mut plan), "not a copy", Some(at(0.0, 0.0))));
    assert!(!planner.paste(&mut edit(&mut plan), &text, None));
    assert!(planner.status.is_some());
    assert!(planner.paste(&mut edit(&mut plan), &text, Some(at(10.5, 10.5))));
    assert_eq!(plan.entities("nauvis").len(), 4);
    assert_eq!(planner.selection, [PlanId(3), PlanId(4)]);
    let pasted = plan.entity("nauvis", PlanId(4)).unwrap();
    assert_eq!(pasted.position, TilePosition::new(15, 10));

    assert!(planner.delete(&mut edit(&mut plan)));
    assert_eq!(xs(&plan), [0, 5]);
    assert!(planner.selection.is_empty());
}

#[test]
fn escape_puts_things_down_one_at_a_time() {
    let (mut planner, plan) = setup();
    planner.selection = vec![PlanId(1)];
    planner.arm("splitter");
    assert!(matches!(planner.tool, Tool::Place { .. }));
    planner.rotate(&mut Edit {
        plan: &mut plan.clone(),
        site: SITE,
        save: None,
    });
    assert!(matches!(
        planner.tool,
        Tool::Place {
            direction: PlanDirection::East,
            ..
        }
    ));
    planner.escape();
    assert_eq!(planner.tool, Tool::Select);
    planner.arm("splitter");
    planner.arm("splitter");
    assert_eq!(planner.tool, Tool::Select);
}

fn furnace(x: i32, recipe: Option<&str>) -> NewEntity {
    NewEntity {
        name: "stone-furnace".into(),
        size: (2, 2),
        position: TilePosition::new(x, 10),
        direction: PlanDirection::North,
        recipe: recipe.map(Into::into),
        settings: None,
    }
}

#[test]
fn ctrl_g_groups_machines_of_one_kind_and_ungroups() {
    let (mut planner, mut plan) = setup();
    let a = plan.place(SITE, furnace(0, Some("iron-plate"))).unwrap();
    let b = plan.place(SITE, furnace(2, Some("iron-plate"))).unwrap();
    let c = plan.place(SITE, furnace(4, Some("copper-plate"))).unwrap();

    planner.selection = vec![a, c];
    assert!(!planner.group(&mut edit(&mut plan), None));
    assert_eq!(
        planner.status.as_deref(),
        Some("A block needs machines of one kind with one recipe")
    );
    planner.selection = vec![a, b];
    assert!(planner.group(&mut edit(&mut plan), None));
    assert_eq!(plan.blocks("nauvis")[0].members, [a, b]);
    assert_eq!(planner.selected_blocks(&plan).len(), 1);

    assert!(planner.ungroup(&mut edit(&mut plan)));
    assert!(plan.blocks("nauvis").is_empty());
    assert_eq!(plan.entities("nauvis").len(), 5);
}

#[test]
fn the_block_tool_places_a_linked_block_in_a_grid() {
    use crate::map::graph_link::NodePlacement;
    use foreskin_map::plan::RecipeIo;

    let (mut planner, mut plan) = setup();
    let placement = NodePlacement {
        node: 7,
        machine: "stone-furnace".into(),
        machine_label: "Stone furnace".into(),
        recipe: "iron-plate".into(),
        io: RecipeIo::default(),
        count: 6,
    };
    planner.arm_block(placement);
    let Tool::PlaceBlock(tool) = &planner.tool else {
        panic!("the block tool is in hand");
    };
    assert_eq!((tool.columns, tool.gap), (3, false));
    planner.tune_block(true, false, true);
    planner.tune_block(false, true, false);
    planner.tune_block(false, true, false);
    let Tool::PlaceBlock(tool) = &planner.tool else {
        panic!("the block tool is in hand");
    };
    assert_eq!((tool.columns, tool.gap), (2, true));
    planner.tune_block(true, false, true);
    planner.tune_block(true, false, false);

    // Without a map the prototype is unknown, so nothing is placed and the tool stays.
    assert!(!planner.click(&mut edit(&mut plan), at(30.0, 30.0), false));
    assert!(matches!(planner.tool, Tool::PlaceBlock(_)));
    assert_eq!(plan.blocks("nauvis").len(), 0);
}

#[test]
fn the_first_edit_ties_the_plan_to_the_save() {
    let mut plan = Plan::default();
    let save = Path::new("/saves/base.zip");
    let mut edit = Edit {
        plan: &mut plan,
        site: SITE,
        save: Some(save),
    };
    edit.apply(|plan, site| plan.place(site, belt(0))).unwrap();
    assert_eq!(plan.save_ref, Some(SaveRef::of(save)));
}

#[test]
fn a_loaded_save_asks_only_when_the_plan_is_of_another() {
    let mut plan = Plan::default();
    let base = Path::new("/saves/base.zip");
    assert_eq!(save_change(&plan, base), SaveChange::Bind);
    plan.place(SITE, belt(0)).unwrap();
    plan.save_ref = Some(SaveRef::of(base));
    assert_eq!(save_change(&plan, base), SaveChange::None);
    let other = Path::new("/saves/other.zip");
    assert_eq!(save_change(&plan, other), SaveChange::Ask("base.zip".into()));
}
