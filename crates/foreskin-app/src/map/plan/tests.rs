use std::path::Path;

use eframe::egui::{self, Event, Key};
use foreskin_map::geometry::{Position, TilePosition};
use foreskin_map::plan::{Clipboard, NewEntity, Plan, PlanDirection, PlanError, PlanId, SaveRef, Site};

use super::panel::PanelOutput;
use super::remove::RightClick;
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

    assert!(planner.delete(&mut edit(&mut plan)));
    assert!(plan.entities("nauvis").is_empty());
    assert!(planner.selection.is_empty());
}

#[test]
fn ctrl_c_and_ctrl_v_put_the_copy_in_hand_and_clicks_place_it_again_and_again() {
    let (mut planner, mut plan) = setup();
    assert_eq!(planner.copy(&plan), None);
    planner.selection = vec![PlanId(1), PlanId(2)];
    let text = planner.copy(&plan).unwrap();
    assert!(planner.selection.is_empty());
    assert!(planner.holds_copy());
    assert_eq!(plan.entities("nauvis").len(), 2);

    planner.escape();
    planner.paste("not a copy");
    assert_eq!(planner.tool, Tool::Select);
    planner.paste(&text);
    assert!(planner.holds_copy());
    assert_eq!(plan.entities("nauvis").len(), 2);

    // Six tiles wide: the centre tile is the 4th, so the box starts three tiles left of it.
    assert!(planner.click(&mut edit(&mut plan), at(10.5, 10.5), false));
    assert_eq!(plan.entities("nauvis").len(), 4);
    assert_eq!(
        plan.entity("nauvis", PlanId(4)).unwrap().position,
        TilePosition::new(12, 10)
    );
    assert!(planner.holds_copy());
    assert!(planner.click(&mut edit(&mut plan), at(10.5, 20.5), false));
    assert_eq!(plan.entities("nauvis").len(), 6);

    // A drag with the copy in hand places at the release.
    planner.press(&plan, at(0.5, 30.5), false);
    assert!(planner.release(&mut edit(&mut plan), at(10.5, 30.5), false));
    assert_eq!(plan.entities("nauvis").len(), 8);
    assert!(planner.holds_copy());
}

#[test]
fn one_blocked_entry_refuses_the_whole_copy_and_says_why() {
    let (mut planner, mut plan) = setup();
    planner.selection = vec![PlanId(1), PlanId(2)];
    planner.copy(&plan);
    plan.place(SITE, belt(12)).unwrap();
    let before = plan.clone();
    // The copy would stand on x 7 and 12; 12 is taken.
    assert!(!planner.click(&mut edit(&mut plan), at(10.5, 0.5), false));
    assert_eq!(plan, before);
    assert_eq!(planner.status.as_deref(), Some("Blocked by transport-belt at 12, 0"));
    assert!(planner.holds_copy());
}

#[test]
fn turning_and_flipping_change_the_copy_in_hand_only() {
    let (mut planner, mut plan) = setup();
    planner.selection = vec![PlanId(1), PlanId(2)];
    let text = planner.copy(&plan).unwrap();
    assert!(!planner.rotate(&mut edit(&mut plan)));
    assert_eq!(plan.entities("nauvis").len(), 2);
    assert!(planner.click(&mut edit(&mut plan), at(10.5, 10.5), false));
    // Turned to a column of two with its centre on the tile.
    let turned: Vec<_> = plan
        .entities("nauvis")
        .iter()
        .skip(2)
        .map(|e| (e.position.x, e.direction))
        .collect();
    assert_eq!(turned, [(10, PlanDirection::East), (10, PlanDirection::East)]);
    planner.rotate_back(&mut edit(&mut plan));
    assert!(planner.flip_copy(true));
    assert!(planner.flip_copy(false));
    assert_eq!(Clipboard::from_text(&text).unwrap().to_text(), text);
}

#[test]
fn ctrl_x_copies_and_deletes_as_one_undo_step() {
    let (mut planner, mut plan) = setup();
    planner.history_sync(&plan);
    planner.selection = vec![PlanId(1), PlanId(2)];
    let (text, changed) = planner.cut(&mut edit(&mut plan));
    assert!(changed);
    planner.history_commit(&plan);
    assert!(plan.entities("nauvis").is_empty());
    assert!(planner.holds_copy());
    assert!(planner.selection.is_empty());
    assert!(Clipboard::from_text(&text.unwrap()).is_some());
    assert!(planner.undo(&mut plan));
    assert_eq!(xs(&plan), [0, 5]);
    assert_eq!(planner.cut(&mut edit(&mut plan)), (None, false));
}

#[test]
fn g_flips_only_with_a_copy_in_hand() {
    let key = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    let ctx = egui::Context::default();
    let (mut planner, mut plan) = setup();
    let flipped = |planner: &Planner| match &planner.tool {
        Tool::Paste(copy) => copy
            .at(TilePosition::new(0, 0))
            .iter()
            .map(|e| e.position.y)
            .collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    // Not held: G is the block gap and changes nothing here.
    let mut edit = edit(&mut plan);
    assert!(!super::input::apply_event(
        &mut planner,
        &ctx,
        &mut edit,
        &key(Key::G),
        None,
        None
    ));
    assert_eq!(planner.tool, Tool::Select);

    planner.selection = vec![PlanId(1), PlanId(2)];
    planner.copy(edit.plan);
    let turned = planner.turn_copy(false);
    assert!(turned);
    let before = flipped(&planner);
    super::input::apply_event(&mut planner, &ctx, &mut edit, &key(Key::G), None, None);
    assert_ne!(flipped(&planner), before);
    super::input::apply_event(&mut planner, &ctx, &mut edit, &key(Key::G), None, None);
    assert_eq!(flipped(&planner), before);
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

fn machine(name: &str, size: (u32, u32), at: TilePosition, direction: PlanDirection) -> NewEntity {
    NewEntity {
        name: name.into(),
        size,
        position: at,
        direction,
        recipe: None,
        settings: None,
    }
}

#[test]
fn q_clears_tool_selection_and_drag_at_once() {
    let (mut planner, plan) = setup();
    planner.selection = vec![PlanId(1)];
    planner.arm("splitter");
    planner.selection = vec![PlanId(1)];
    planner.drag = Some(Drag::Select {
        from: at(0.0, 0.0),
        to: at(1.0, 1.0),
    });
    planner.clear_or_pipette(&plan, SITE, Some(at(0.5, 0.5)));
    assert_eq!(planner.tool, Tool::Select);
    assert!(planner.selection.is_empty());
    assert!(planner.drag.is_none());

    // A selection alone is cleared, without picking what is under the pointer.
    planner.selection = vec![PlanId(1)];
    planner.clear_or_pipette(&plan, SITE, Some(at(0.5, 0.5)));
    assert!(planner.selection.is_empty());
    assert_eq!(planner.tool, Tool::Select);
}

#[test]
fn q_picks_the_planned_entity_under_the_pointer() {
    let (mut planner, mut plan) = setup();
    plan.place(
        SITE,
        machine(
            "assembling-machine-1",
            (3, 3),
            TilePosition::new(10, 10),
            PlanDirection::East,
        ),
    )
    .unwrap();

    planner.clear_or_pipette(&plan, SITE, Some(at(11.5, 11.5)));
    assert_eq!(
        planner.tool,
        Tool::Place {
            name: "assembling-machine-1".into(),
            direction: PlanDirection::East
        }
    );

    planner.clear_or_pipette(&plan, SITE, Some(at(11.5, 11.5)));
    assert_eq!(planner.tool, Tool::Select);
    planner.clear_or_pipette(&plan, SITE, Some(at(0.5, 0.5)));
    assert!(matches!(&planner.tool, Tool::Belt { name, .. } if name == "transport-belt"));

    planner.clear_or_pipette(&plan, SITE, None);
    assert_eq!(planner.tool, Tool::Select);
    // Empty ground does nothing.
    planner.clear_or_pipette(&plan, SITE, Some(at(30.5, 30.5)));
    assert_eq!(planner.tool, Tool::Select);
    assert!(planner.selection.is_empty());
}

/// Grass on chunk 0,0 with built entities: a west assembler, an east one, a belt and a cliff.
fn built_map() -> foreskin_map::snapshot::MapSnapshot {
    use foreskin_map::geometry::{BoundingBox, CHUNK_SIZE, ChunkPosition, Direction};
    use foreskin_map::snapshot::{
        Chunk, Entity, EntityDetails, EntityPrototype, MapSnapshot, Surface, TileId, TilePrototype, TileRun,
    };

    let prototype = |name: &str, kind: &str, half: f64| EntityPrototype {
        name: name.into(),
        kind: kind.into(),
        tile_width: 1,
        tile_height: 1,
        collision_box: BoundingBox {
            left_top: Position::new(-half, -half),
            right_bottom: Position::new(half, half),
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
        prototype("assembling-machine-1", "assembling-machine", 1.4),
        prototype("cliff", "cliff", 1.4),
        prototype("fast-belt", "transport-belt", 0.4),
    ];
    let entity = |prototype: u32, x: f64, direction: Direction| Entity {
        prototype: foreskin_map::snapshot::PrototypeId(prototype),
        position: Position::new(x, 10.5),
        direction,
        details: EntityDetails::Plain,
    };
    let entities = vec![
        entity(0, 5.5, Direction::EAST),
        entity(0, 12.5, Direction::WEST),
        entity(1, 18.5, Direction::NORTH),
        entity(2, 24.5, Direction::SOUTH),
    ];
    let chunk = Chunk {
        position: ChunkPosition::new(0, 0),
        tiles: vec![TileRun {
            tile: TileId(0),
            count: (CHUNK_SIZE * CHUNK_SIZE) as u16,
        }],
        entities: 0..entities.len() as u32,
    };
    let surface = Surface {
        game_index: 1,
        name: "nauvis".into(),
        label: "Nauvis".into(),
        zone: None,
        chunks: vec![chunk],
        entities,
    };
    let tiles = vec![TilePrototype {
        name: "grass".into(),
        map_color: None,
    }];
    MapSnapshot::new(Default::default(), vec![surface], prototypes, tiles)
}

#[test]
fn q_picks_the_built_entity_under_the_pointer() {
    let snapshot = built_map();
    let site = Site {
        surface: "nauvis",
        map: Some(&snapshot),
    };
    let plan = Plan::default();
    let mut planner = Planner::default();
    planner.set_surface("nauvis");

    planner.clear_or_pipette(&plan, site, Some(at(5.5, 10.5)));
    assert_eq!(
        planner.tool,
        Tool::Place {
            name: "assembling-machine-1".into(),
            direction: PlanDirection::East
        }
    );
    planner.clear_or_pipette(&plan, site, None);
    planner.clear_or_pipette(&plan, site, Some(at(12.5, 10.5)));
    assert_eq!(
        planner.tool,
        Tool::Place {
            name: "assembling-machine-1".into(),
            direction: PlanDirection::West
        }
    );
    planner.clear_or_pipette(&plan, site, None);

    planner.clear_or_pipette(&plan, site, Some(at(24.5, 10.5)));
    assert!(matches!(&planner.tool, Tool::Belt { name, .. } if name == "fast-belt"));
    planner.clear_or_pipette(&plan, site, None);
    assert_eq!(planner.tool, Tool::Select);

    // A built type that cannot be planned, and empty ground, do nothing.
    planner.clear_or_pipette(&plan, site, Some(at(18.5, 10.5)));
    assert_eq!(planner.tool, Tool::Select);
    planner.clear_or_pipette(&plan, site, Some(at(30.5, 30.5)));
    assert_eq!(planner.tool, Tool::Select);
}

#[test]
fn shift_r_turns_back_and_blocked_turns_change_nothing() {
    let (mut planner, mut plan) = setup();
    let inserter = plan
        .place(
            SITE,
            machine("inserter", (1, 1), TilePosition::new(0, 5), PlanDirection::North),
        )
        .unwrap();
    planner.selection = vec![inserter];
    assert!(planner.rotate_back(&mut edit(&mut plan)));
    assert_eq!(plan.entity("nauvis", inserter).unwrap().direction, PlanDirection::West);
    assert!(planner.rotate(&mut edit(&mut plan)));
    assert_eq!(plan.entity("nauvis", inserter).unwrap().direction, PlanDirection::North);

    let splitter = plan
        .place(
            SITE,
            machine("splitter", (2, 1), TilePosition::new(0, 20), PlanDirection::North),
        )
        .unwrap();
    plan.place(
        SITE,
        machine("transport-belt", (1, 1), TilePosition::new(0, 21), PlanDirection::North),
    )
    .unwrap();
    planner.selection = vec![splitter];
    let before = plan.clone();
    assert!(!planner.rotate_back(&mut edit(&mut plan)));
    assert!(planner.status.is_some());
    assert_eq!(plan, before);

    // In hand it turns the held direction.
    planner.arm("splitter");
    planner.rotate_back(&mut edit(&mut plan));
    assert!(matches!(
        planner.tool,
        Tool::Place {
            direction: PlanDirection::West,
            ..
        }
    ));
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

/// What `handle` does around an edit: sync, edit, commit.
fn edited(planner: &mut Planner, plan: &mut Plan, x: i32) {
    planner.history_sync(plan);
    plan.place(SITE, belt(x)).unwrap();
    planner.history_commit(plan);
}

#[test]
fn undo_restores_the_plan_and_redo_applies_it_again() {
    let (mut planner, mut plan) = setup();
    planner.history_sync(&plan);
    edited(&mut planner, &mut plan, 9);
    assert_eq!(xs(&plan), [0, 5, 9]);
    planner.selection = vec![PlanId(3)];
    assert!(planner.undo(&mut plan));
    assert_eq!(xs(&plan), [0, 5]);
    assert!(planner.selection.is_empty());
    planner.tool = Tool::Place {
        name: "transport-belt".into(),
        direction: PlanDirection::North,
    };
    planner.selection = vec![PlanId(1)];
    assert!(planner.redo(&mut plan));
    assert_eq!(xs(&plan), [0, 5, 9]);
    assert!(planner.selection.is_empty());
    assert!(matches!(planner.tool, Tool::Place { .. }));
    assert!(!planner.redo(&mut plan));
    assert!(planner.undo(&mut plan));
    assert!(!planner.undo(&mut plan));
}

#[test]
fn a_plan_changed_outside_the_builder_clears_the_history() {
    let (mut planner, mut plan) = setup();
    planner.history_sync(&plan);
    edited(&mut planner, &mut plan, 9);
    plan.place(SITE, belt(12)).unwrap();
    planner.history_sync(&plan);
    assert!(!planner.undo(&mut plan));
    assert_eq!(xs(&plan), [0, 5, 9, 12]);
}

/// One frame of the Build panel: what it reports and where `label` was painted.
fn panel_frame(
    ctx: &egui::Context,
    planner: &mut Planner,
    plan: &mut Plan,
    events: Vec<Event>,
    label: &str,
) -> (PanelOutput, Option<egui::Pos2>) {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))),
        events,
        ..Default::default()
    };
    let (snapshot, library) = (built_map(), foreskin_template::Library::new("/nonexistent"));
    let mut shown = PanelOutput::default();
    let mut output = ctx.run_ui(input, |ui| {
        shown = show_panel(planner, ui, &mut edit(plan), &snapshot, None, &library);
    });
    // There is no painter to hand the font textures to.
    output.textures_delta.clear();
    let at = output.shapes.iter().find_map(|clipped| match &clipped.shape {
        egui::Shape::Text(text) if text.galley.text() == label => Some(text.visual_bounding_rect().center()),
        _ => None,
    });
    (shown, at)
}

#[test]
fn a_panel_edit_is_one_step_and_keeps_the_earlier_ones() {
    let (mut planner, mut plan) = setup();
    let a = plan.place(SITE, furnace(0, Some("iron-plate"))).unwrap();
    let b = plan.place(SITE, furnace(2, Some("iron-plate"))).unwrap();
    edited(&mut planner, &mut plan, 9);
    planner.selection = vec![a, b];

    let ctx = egui::Context::default();
    let label = "Group into block";
    let (_, at) = panel_frame(&ctx, &mut planner, &mut plan, Vec::new(), label);
    let pos = at.unwrap();
    let button = |pressed| Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let press = vec![Event::PointerMoved(pos), button(true)];
    panel_frame(&ctx, &mut planner, &mut plan, press, label);
    let (output, _) = panel_frame(&ctx, &mut planner, &mut plan, vec![button(false)], label);
    assert!(output.changed);
    // The next canvas pass.
    planner.history_sync(&plan);

    assert!(planner.undo(&mut plan));
    assert!(plan.blocks("nauvis").is_empty());
    assert_eq!(plan.entities("nauvis").len(), 5);
    assert!(planner.undo(&mut plan));
    assert_eq!(plan.entities("nauvis").len(), 4);
}

#[test]
fn a_chosen_recipe_can_be_undone_and_redone() {
    let (mut planner, mut plan) = setup();
    let id = plan.place(SITE, furnace(0, None)).unwrap();
    edited(&mut planner, &mut plan, 9);
    let recipe = |plan: &Plan| plan.entity("nauvis", id).unwrap().recipe.clone();
    planner
        .set_recipe(&mut plan, "nauvis", id, "iron-plate".into())
        .unwrap();
    planner.history_sync(&plan);

    assert!(planner.undo(&mut plan));
    assert_eq!(recipe(&plan), None);
    assert!(planner.redo(&mut plan));
    assert_eq!(recipe(&plan).as_deref(), Some("iron-plate"));
    assert!(planner.undo(&mut plan));
    assert!(planner.undo(&mut plan));
    assert_eq!(xs(&plan), [0, 5, 0]);
}

#[test]
fn an_unchanged_or_refused_recipe_adds_no_step() {
    let (mut planner, mut plan) = setup();
    let id = plan.place(SITE, furnace(0, Some("iron-plate"))).unwrap();
    edited(&mut planner, &mut plan, 9);
    let before = plan.clone();

    planner
        .set_recipe(&mut plan, "nauvis", id, "iron-plate".into())
        .unwrap();
    let refused = planner.set_recipe(&mut plan, "nauvis", PlanId(99), "iron-plate".into());
    assert_eq!(refused, Err(PlanError::Unknown));
    assert_eq!(plan, before);

    // The one step left is the earlier edit.
    assert!(planner.undo(&mut plan));
    assert_eq!(xs(&plan), [0, 5, 0]);
    assert!(!planner.undo(&mut plan));
}

#[test]
fn reset_clears_the_history() {
    let (mut planner, mut plan) = setup();
    planner.history_sync(&plan);
    edited(&mut planner, &mut plan, 9);
    planner.reset();
    assert!(!planner.undo(&mut plan));
    assert_eq!(xs(&plan), [0, 5, 9]);
}

#[test]
fn right_click_removes_the_planned_entity_with_any_tool() {
    let (mut planner, mut plan) = setup();
    planner.arm("transport-belt");
    planner.selection = vec![PlanId(1), PlanId(2)];
    planner.history_sync(&plan);
    let point = at(0.5, 0.5);
    assert_eq!(planner.remove_along(&mut edit(&mut plan), point, point), Some(true));
    planner.history_commit(&plan);
    assert_eq!(xs(&plan), [5]);
    assert_eq!(planner.selection, [PlanId(2)]);
    assert!(matches!(planner.tool, Tool::Place { .. }));
    assert!(planner.undo(&mut plan));
    assert_eq!(xs(&plan), [0, 5]);
}

#[test]
fn right_click_on_empty_ground_puts_the_tool_down_or_asks_for_the_link_menu() {
    let (mut planner, mut plan) = setup();
    let point = at(3.5, 3.5);
    planner.arm("transport-belt");
    assert_eq!(planner.right_click(&mut edit(&mut plan), point), RightClick::PutDown);
    assert_eq!(planner.tool, Tool::Select);
    assert_eq!(xs(&plan), [0, 5]);
    assert_eq!(planner.right_click(&mut edit(&mut plan), point), RightClick::LinkMenu);
    assert_eq!(xs(&plan), [0, 5]);
}

#[test]
fn right_click_and_drag_never_remove_built_entities() {
    let snapshot = built_map();
    let site = Site {
        surface: "nauvis",
        map: Some(&snapshot),
    };
    let mut plan = Plan::default();
    let mut planner = Planner::default();
    planner.set_surface("nauvis");
    let mut edit = Edit {
        plan: &mut plan,
        site,
        save: None,
    };
    let built = at(5.5, 10.5);
    assert_eq!(planner.right_click(&mut edit, built), RightClick::LinkMenu);
    planner.arm("transport-belt");
    assert_eq!(planner.right_click(&mut edit, built), RightClick::PutDown);
    planner.remove_begin(at(0.5, 10.5));
    assert!(!planner.remove_drag(&mut edit, at(20.5, 10.5)));
    planner.remove_end();
    assert!(plan.is_empty());
    assert!(!planner.undo(&mut plan));
}

#[test]
fn right_drag_diagonal_jump_over_a_tile_corner_region_still_hits() {
    let (mut planner, mut plan) = setup();
    planner.remove_begin(at(-0.4, 1.4));
    // One jump along x + y = 1 crosses the middle of tile 0,0 only.
    assert!(planner.remove_drag(&mut edit(&mut plan), at(1.4, -0.4)));
    planner.remove_end();
    assert_eq!(xs(&plan), [5]);
}

#[test]
fn right_drag_removes_everything_crossed_as_one_undo_step() {
    let (mut planner, mut plan) = setup();
    planner.history_sync(&plan);
    planner.remove_begin(at(-1.0, 0.5));
    // A fast move over the first belt, then one jump over the second.
    for to in [at(2.0, 0.5), at(9.0, 0.5)] {
        planner.history_sync(&plan);
        assert!(planner.remove_drag(&mut edit(&mut plan), to));
        planner.history_commit(&plan);
    }
    planner.remove_end();
    assert!(xs(&plan).is_empty());
    assert!(planner.undo(&mut plan));
    assert_eq!(xs(&plan), [0, 5]);
    assert!(!planner.undo(&mut plan));
}

#[test]
fn alt_d_toggles_the_deconstruction_tool_and_q_esc_right_click_drop_it() {
    let alt_d = Event::Key {
        key: Key::D,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::ALT,
    };
    let ctx = egui::Context::default();
    let (mut planner, mut plan) = setup();
    let mut edit = edit(&mut plan);
    super::input::apply_event(&mut planner, &ctx, &mut edit, &alt_d, None, None);
    assert_eq!(planner.tool, Tool::Decon);
    super::input::apply_event(&mut planner, &ctx, &mut edit, &alt_d, None, None);
    assert_eq!(planner.tool, Tool::Select);

    planner.toggle_decon();
    assert!(planner.holds_decon());
    planner.toggle_decon();
    assert_eq!(planner.tool, Tool::Select);

    planner.toggle_decon();
    planner.clear_or_pipette(edit.plan, edit.site, None);
    assert_eq!(planner.tool, Tool::Select);
    planner.toggle_decon();
    planner.escape();
    assert_eq!(planner.tool, Tool::Select);
    planner.toggle_decon();
    assert_eq!(planner.right_click(&mut edit, at(3.5, 3.5)), RightClick::PutDown);
    assert_eq!(planner.tool, Tool::Select);
}

#[test]
fn decon_box_removes_everything_it_reaches_as_one_undo_step() {
    let (mut planner, mut plan) = setup();
    planner.toggle_decon();
    planner.history_sync(&plan);
    planner.press(&plan, at(-1.0, -1.0), false);
    planner.drag_to(at(6.0, 2.0));
    assert_eq!(planner.decon_marked(&plan, "nauvis"), [PlanId(1), PlanId(2)]);
    assert!(planner.release(&mut edit(&mut plan), at(6.0, 2.0), false));
    planner.history_commit(&plan);
    assert!(xs(&plan).is_empty());
    assert!(planner.holds_decon());
    assert!(planner.undo(&mut plan));
    assert_eq!(xs(&plan), [0, 5]);
    assert!(!planner.undo(&mut plan));
}

#[test]
fn decon_click_removes_one_and_an_empty_box_changes_nothing() {
    let (mut planner, mut plan) = setup();
    planner.toggle_decon();
    planner.history_sync(&plan);
    assert!(planner.click(&mut edit(&mut plan), at(5.5, 0.5), false));
    planner.history_commit(&plan);
    assert_eq!(xs(&plan), [0]);
    planner.press(&plan, at(2.0, 2.0), false);
    assert!(!planner.release(&mut edit(&mut plan), at(4.0, 4.0), false));
    assert!(!planner.click(&mut edit(&mut plan), at(9.5, 9.5), false));
    assert_eq!(xs(&plan), [0]);
    assert!(planner.undo(&mut plan));
    assert_eq!(xs(&plan), [0, 5]);
}

#[test]
fn decon_never_removes_built_entities() {
    let snapshot = built_map();
    let site = Site {
        surface: "nauvis",
        map: Some(&snapshot),
    };
    let mut plan = Plan::default();
    let mut planner = Planner::default();
    planner.set_surface("nauvis");
    planner.toggle_decon();
    let mut edit = Edit {
        plan: &mut plan,
        site,
        save: None,
    };
    planner.press(edit.plan, at(0.0, 9.0), false);
    assert!(!planner.release(&mut edit, at(30.0, 12.0), false));
    assert!(!planner.click(&mut edit, at(5.5, 10.5), false));
    assert!(plan.is_empty());
}
