use super::*;
use crate::map::graph_link::NodePlacement;
use foreskin_map::plan::RecipeIo;
use foreskin_map::snapshot::MapSnapshot;

/// Arms the block tool for node 7 and clicks, with the history handled as `handle` does.
fn place(planner: &mut Planner, plan: &mut Plan, map: &MapSnapshot, point: Position) -> bool {
    planner.arm_block(NodePlacement {
        node: 7,
        machine: "assembling-machine-1".into(),
        machine_label: "Assembling machine 1".into(),
        recipe: "iron-gear-wheel".into(),
        io: RecipeIo::default(),
        count: 1,
    });
    let site = Site {
        surface: "nauvis",
        map: Some(map),
    };
    let mut edit = Edit { plan, site, save: None };
    planner.history_sync(edit.plan);
    let changed = planner.click(&mut edit, point, false);
    if changed {
        planner.history_commit(edit.plan);
    }
    changed
}

fn armed() -> (Planner, Plan, MapSnapshot) {
    let mut planner = Planner::default();
    planner.set_surface("nauvis");
    (planner, Plan::default(), built_map())
}

#[test]
fn a_refused_placement_keeps_the_old_tie_and_the_undo_history() {
    let (mut planner, mut plan, map) = armed();
    assert!(place(&mut planner, &mut plan, &map, at(2.5, 20.5)));
    let before = plan.clone();

    // A built machine stands here.
    assert!(!place(&mut planner, &mut plan, &map, at(5.5, 10.5)));
    assert_eq!(plan, before);
    assert!(planner.status.is_some());
    assert!(matches!(planner.tool, Tool::PlaceBlock(_)));

    planner.history_sync(&plan);
    assert!(planner.undo(&mut plan));
    assert!(plan.blocks("nauvis").is_empty());
}

#[test]
fn a_second_placement_moves_the_tie_to_the_new_block() {
    let (mut planner, mut plan, map) = armed();
    assert!(place(&mut planner, &mut plan, &map, at(2.5, 20.5)));
    assert!(place(&mut planner, &mut plan, &map, at(8.5, 20.5)));

    let [old, new] = plan.blocks("nauvis") else {
        panic!("both blocks are on the map");
    };
    assert_eq!((old.graph_node, old.members.len()), (None, 1));
    assert_eq!(new.graph_node, Some(7));
    assert!(matches!(planner.tool, Tool::Select));
    assert_eq!(planner.selection, new.members);
}
