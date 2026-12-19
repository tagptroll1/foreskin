use std::sync::Arc;

use eframe::egui::{Key, Rect, pos2, vec2};
use foreskin_data::load::{LoadOptions, Preset, load_preset};
use foreskin_graph::annotations::{AnnotationLayer, ShapeDefaults};
use foreskin_graph::graph::Graph;
use foreskin_graph::quality::ItemQualityPair;

use super::*;
use crate::canvas::interact::drag::DragSettings;
use crate::canvas::layout::BadgeRows;

const NONE: Modifiers = Modifiers::NONE;
const CTRL: Modifiers = Modifiers::COMMAND;
const ALT: Modifiers = Modifiers::ALT;
const LEFT: PointerButton = PointerButton::Primary;

fn ids(list: &[i32]) -> BTreeSet<NodeId> {
    list.iter().map(|&i| NodeId(i)).collect()
}

#[test]
fn box_select_modifiers() {
    let selected = ids(&[1, 2]);
    let boxed = ids(&[2, 3]);
    let after = |modifiers| {
        let mut result = selected.clone();
        box_commit(&mut result, &boxed, modifiers);
        result
    };
    assert_eq!(after(NONE), ids(&[2, 3]));
    assert_eq!(after(CTRL), ids(&[1, 2, 3]));
    assert_eq!(after(ALT), ids(&[1]));
    assert_eq!(box_highlight(&selected, &boxed, NONE), ids(&[2, 3]));
    assert_eq!(box_highlight(&selected, &boxed, CTRL), ids(&[1, 2, 3]));
    assert_eq!(box_highlight(&selected, &boxed, ALT), ids(&[1]));
}

#[test]
fn zones_axis_lock_and_move_units() {
    assert_eq!(zone(Point::new(10, -5), Point::new(-10, 5)), rect(-10, -5, 20, 10));
    let origin = Point::new(0, 0);
    let location = Point::new(48, 12);
    assert_eq!(lock_to_axis(location, Point::new(50, 10), origin), Point::new(48, 0));
    assert_eq!(lock_to_axis(location, Point::new(10, 50), origin), Point::new(0, 12));
    assert_eq!(move_unit(0, 0, false), 6);
    assert_eq!(move_unit(0, 0, true), 24);
    assert_eq!(move_unit(12, 48, true), 48);
    assert_eq!(move_unit(12, 12, true), 48);
}

#[test]
fn snap_to_grid() {
    let grid = Grid { unit: 12, show: true };
    assert_eq!(grid.align_point(Point::new(17, -19)), Point::new(12, -24));
    let hidden = Grid { unit: 12, show: false };
    assert_eq!(hidden.align_point(Point::new(17, -19)), Point::new(17, -19));
}

#[test]
fn the_badge_strip_of_a_tab_is_part_of_the_tab() {
    let mut fixture = Fixture::new();
    fixture.layout = LayoutOptions {
        badge_rows: BadgeRows::new(true, true),
        node_limit: 100,
        ..LayoutOptions::default()
    };
    let mut strip_hits = 0;
    fixture.act(|_, target| {
        let layouts = target.layouts();
        let layout = layouts.iter().find(|l| l.id == NodeId(0)).unwrap_or(&layouts[0]);
        let tab = layout.inputs.iter().chain(&layout.outputs).next().unwrap();
        assert!(tab.badge_strip > 0);
        let below = tab.far_side_below(layout.direction);
        let half = tab.height / 2;
        let y = tab.center.y + if below { half - 1 } else { 1 - half };
        let point = Point::new(tab.center.x, y);
        assert!(layout.on_tab(point));
        strip_hits += 1;
        // Without badges the same point is off the tab.
        target.layout = LayoutOptions::default();
        let plain = target.layouts();
        let plain = plain.iter().find(|l| l.id == layout.id).unwrap();
        assert!(!plain.on_tab(point));
    });
    assert_eq!(strip_hits, 1);
}

/// Two supplier nodes at (0, 0) and (480, 0), seen with graph (0, 0) at screen (400, 300).
struct Fixture {
    session: Session,
    layer: AnnotationLayer,
    view: Viewport,
    controller: Controller,
    first: NodeId,
    second: NodeId,
    smart_direction: bool,
    layout: LayoutOptions,
}

impl Fixture {
    fn new() -> Self {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/presets");
        let options = LoadOptions {
            load_icons: false,
            filter_recipes: true,
        };
        let data = load_preset(&Preset::new("Factorio 2.0 Vanilla", dir), options, |_, _| {}).unwrap();
        let item = data.items().get("iron-plate").copied().unwrap();
        let item = ItemQualityPair::new(item, data.default_quality());
        let mut graph = Graph::new();
        graph.default_assembler_quality = Some(data.default_quality());
        let mut session = Session::new(graph, Arc::new(data));
        let first = session.create_supplier_node(item, Point::new(0, 0));
        let second = session.create_supplier_node(item, Point::new(480, 0));
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        Self {
            session,
            layer: AnnotationLayer::default(),
            view: Viewport::new(Point::default(), 1.0, screen),
            controller: Controller::default(),
            first,
            second,
            smart_direction: true,
            layout: LayoutOptions::default(),
        }
    }

    fn act(&mut self, act: impl FnOnce(&mut Controller, &mut Target)) {
        let mut target = Target {
            session: &mut self.session,
            annotations: &mut self.layer,
            shapes: ShapeDefaults::default(),
            view: &mut self.view,
            grid: Grid { unit: 12, show: true },
            major: 0,
            round_assemblers: false,
            detail: Detail::Medium,
            links: DragSettings {
                smart_direction: self.smart_direction,
                icons_only: false,
            },
            layout: self.layout,
        };
        act(&mut self.controller, &mut target);
    }

    fn release(&mut self, at: Pos2, button: PointerButton, modifiers: Modifiers) {
        self.act(|controller, target| controller.mouse_up(target, at, button, modifiers));
    }

    fn drag(&mut self, from: (f32, f32), to: (f32, f32), button: PointerButton, modifiers: Modifiers) {
        let (from, to) = (pos2(from.0, from.1), pos2(to.0, to.1));
        self.act(|controller, target| {
            controller.mouse_down(target, from, button, modifiers);
            // The first move past the threshold only starts the drag.
            controller.mouse_move(target, from + vec2(10.0, 0.0));
            controller.mouse_move(target, to);
        });
        self.release(to, button, modifiers);
    }

    fn click(&mut self, at: (f32, f32), modifiers: Modifiers) {
        let at = pos2(at.0, at.1);
        self.act(|controller, target| controller.mouse_down(target, at, LEFT, modifiers));
        self.release(at, LEFT, modifiers);
    }

    fn location(&self, id: NodeId) -> Point {
        self.session.graph().node(id).unwrap().location
    }
}

mod annotations;
mod completed;
mod interactions;

/// `MouseDown_OnAlreadySelectedNode_PreservesMultiSelection` and
/// `MouseDown_OnUnselectedNode_ClearsExistingSelection`.
#[test]
fn pressing_a_node_keeps_or_clears_the_selection() {
    let mut f = Fixture::new();
    let both = BTreeSet::from([f.first, f.second]);
    f.controller.selected = both.clone();
    f.act(|c, t| c.mouse_down(t, pos2(400.0, 300.0), LEFT, NONE));
    assert_eq!(f.controller.selected, both);

    f.controller.selected = BTreeSet::from([f.second]);
    f.act(|c, t| c.mouse_down(t, pos2(400.0, 300.0), LEFT, NONE));
    assert!(f.controller.selected.is_empty());
}

#[test]
fn clicking_and_box_selecting() {
    let mut f = Fixture::new();
    let (first, second) = (f.first, f.second);
    f.click((400.0, 300.0), CTRL);
    assert_eq!(f.controller.selected, BTreeSet::from([first]));
    f.click((400.0, 300.0), CTRL);
    assert!(f.controller.selected.is_empty());

    f.drag((200.0, 150.0), (790.0, 450.0), LEFT, NONE);
    assert!(f.controller.selected.contains(&first));
    f.view.offset = Point::new(-240, 0);
    f.drag((10.0, 150.0), (790.0, 450.0), LEFT, CTRL);
    assert_eq!(f.controller.selected, BTreeSet::from([first, second]));
    f.drag((500.0, 150.0), (790.0, 450.0), LEFT, ALT);
    assert_eq!(f.controller.selected, BTreeSet::from([first]));

    f.click((10.0, 10.0), NONE);
    assert!(f.controller.selected.is_empty());
}

#[test]
fn dragging_moves_the_selection_snapped_to_the_grid() {
    let mut f = Fixture::new();
    f.controller.selected = BTreeSet::from([f.first, f.second]);
    f.drag((400.0, 300.0), (431.0, 355.0), LEFT, NONE);
    assert_eq!(f.location(f.first), Point::new(36, 60));
    assert_eq!(f.location(f.second), Point::new(516, 60));

    // Shift keeps to the axis dragged furthest along.
    f.controller.selected.clear();
    f.act(|controller, target| {
        controller.mouse_down(target, pos2(436.0, 360.0), LEFT, NONE);
        controller.mouse_move(target, pos2(446.0, 360.0));
        controller.set_axis_lock(target, true);
        controller.mouse_move(target, pos2(536.0, 390.0));
    });
    assert_eq!(f.location(f.first), Point::new(132, 60));
    assert_eq!(f.location(f.second), Point::new(516, 60));
}

#[test]
fn right_drag_pans_and_keys_move_and_delete() {
    let mut f = Fixture::new();
    f.drag((100.0, 100.0), (150.0, 130.0), PointerButton::Secondary, NONE);
    assert_eq!(f.view.offset, Point::new(50, 30));

    f.controller.selected = BTreeSet::from([f.first]);
    f.act(|controller, target| {
        assert!(controller.key(target, Key::ArrowRight, false));
        assert!(controller.key(target, Key::ArrowDown, true));
        assert!(!controller.key(target, Key::Q, false));
    });
    assert_eq!(f.location(f.first), Point::new(12, 48));

    assert!(f.controller.can_delete());
    f.controller.delete_selected(&mut f.session);
    assert!(f.session.graph().node(f.first).is_none());
    assert!(f.session.graph().node(f.second).is_some());
}
