//! Selecting, moving, resizing, drawing and copying annotations. The view is 800 x 600 at
//! scale 1, so graph (0, 0) is screen (400, 300).

use eframe::egui::CursorIcon;
use foreskin_graph::annotations::AnnotationId;
use foreskin_graph::save::{Annotation, ShapeAnnotation};

use super::*;
use crate::canvas::interact::menu::{Effect, Entry};

const RIGHT: PointerButton = PointerButton::Secondary;

/// A 100 x 60 shape centred on `x`, `y`, away from the fixture's nodes.
fn add_shape(f: &mut Fixture, x: i32, y: i32) -> AnnotationId {
    f.layer.push(Annotation::Shape(ShapeAnnotation {
        x,
        y,
        width: 100,
        height: 60,
        ..ShapeAnnotation::default()
    }))
}

fn center(f: &Fixture, id: AnnotationId) -> (i32, i32) {
    f.layer.get(id).unwrap().center()
}

fn size(f: &Fixture, id: AnnotationId) -> (i32, i32) {
    f.layer.get(id).unwrap().size()
}

fn menu_at(f: &mut Fixture, at: (f32, f32)) -> Menu {
    let at = pos2(at.0, at.1);
    f.act(|c, t| c.mouse_down(t, at, RIGHT, NONE));
    f.release(at, RIGHT, NONE);
    let request = f.controller.menu_request.take().unwrap();
    f.controller.open_menu(&f.session, request, "").unwrap()
}

fn choose(f: &mut Fixture, menu: &Menu, label: &str) -> Effect {
    let action = menu
        .entries
        .iter()
        .find_map(|entry| match entry {
            Entry::Item { label: l, action, .. } if *l == label => Some(action.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no {label} entry"));
    f.controller.choose(&mut f.session, &mut f.layer, menu, action)
}

#[test]
fn clicking_selects_and_dragging_a_selected_one_moves_it() {
    let mut f = Fixture::new();
    // Centred on screen (200, 100).
    let id = add_shape(&mut f, -200, -200);
    f.controller.selected = BTreeSet::from([f.first]);

    f.click((200.0, 100.0), NONE);
    assert_eq!(f.controller.annotations.selected, BTreeSet::from([id]));
    assert!(f.controller.selected.is_empty());

    f.drag((200.0, 100.0), (231.0, 117.0), LEFT, NONE);
    // Not snapped to the grid.
    assert_eq!(center(&f, id), (-169, -183));

    f.click((231.0, 117.0), CTRL);
    assert!(f.controller.annotations.selected.is_empty());
    f.click((231.0, 117.0), CTRL);
    assert_eq!(f.controller.annotations.selected, BTreeSet::from([id]));
    f.click((231.0, 117.0), ALT);
    assert!(f.controller.annotations.selected.is_empty());

    // A click on empty space deselects.
    f.click((231.0, 117.0), NONE);
    f.click((700.0, 100.0), NONE);
    assert!(f.controller.annotations.selected.is_empty());
}

#[test]
fn a_drag_from_an_unselected_annotation_draws_a_selection_box() {
    let mut f = Fixture::new();
    let id = add_shape(&mut f, -200, -200);
    f.drag((200.0, 100.0), (400.0, 300.0), LEFT, NONE);
    assert_eq!(center(&f, id), (-200, -200));
    assert_eq!(f.controller.annotations.selected, BTreeSet::from([id]));
    assert_eq!(f.controller.selected, BTreeSet::from([f.first]));

    // A box inside it does not take it.
    f.click((700.0, 100.0), NONE);
    f.drag((180.0, 90.0), (220.0, 110.0), LEFT, NONE);
    assert!(f.controller.annotations.selected.is_empty());
}

#[test]
fn nodes_and_annotations_move_together() {
    let mut f = Fixture::new();
    let (first, second) = (f.first, f.second);
    let id = add_shape(&mut f, -200, -200);
    let other = add_shape(&mut f, -200, 100);
    f.controller.selected = BTreeSet::from([first]);
    f.controller.annotations.selected = BTreeSet::from([id, other]);

    // Dragging the annotation takes the node along.
    f.drag((200.0, 100.0), (236.0, 124.0), LEFT, NONE);
    assert_eq!(center(&f, id), (-164, -176));
    assert_eq!(center(&f, other), (-164, 124));
    assert_eq!(f.location(first), Point::new(36, 24));
    assert_eq!(f.location(second), Point::new(480, 0));

    // And the node the annotations.
    f.drag((436.0, 324.0), (460.0, 324.0), LEFT, NONE);
    assert_eq!(f.location(first), Point::new(60, 24));
    assert_eq!(center(&f, id), (-140, -176));

    // As do the arrow keys.
    f.act(|c, t| assert!(c.key(t, Key::ArrowRight, false)));
    assert_eq!(center(&f, other), (-128, 124));
    assert_eq!(f.location(first), Point::new(72, 24));
}

#[test]
fn a_handle_of_a_selected_annotation_resizes_it() {
    let mut f = Fixture::new();
    let id = add_shape(&mut f, -200, -200);
    f.controller.annotations.selected = BTreeSet::from([id]);
    // The bottom right corner is on screen (250, 130).
    let at = f.view.screen_to_graph(pos2(250.0, 130.0));
    assert_eq!(f.controller.cursor(&f.layer, at, 1.0), Some(CursorIcon::ResizeNwSe));
    f.drag((250.0, 130.0), (290.0, 140.0), LEFT, NONE);
    assert_eq!(size(&f, id), (140, 70));
    assert_eq!(center(&f, id), (-180, -195));
}

#[test]
fn add_shape_draws_one_with_the_next_drag() {
    let mut f = Fixture::new();
    let menu = menu_at(&mut f, (100.0, 100.0));
    assert_eq!(choose(&mut f, &menu, "Add Shape"), Effect::None);
    assert!(f.controller.annotations.drawing);
    assert_eq!(
        f.controller.cursor(&f.layer, Point::default(), 1.0),
        Some(CursorIcon::Crosshair)
    );

    f.drag((100.0, 100.0), (220.0, 180.0), LEFT, NONE);
    assert!(!f.controller.annotations.drawing);
    assert!(f.controller.annotations.selected.is_empty());
    let bounds: Vec<_> = f.layer.iter().map(|(_, a)| a.bounds()).collect();
    assert_eq!(bounds, [rect(-300, -200, 120, 80)]);
}

#[test]
fn escape_stops_adding_a_shape() {
    let mut f = Fixture::new();
    f.controller.annotations.drawing = true;
    f.act(|c, t| assert!(!c.key(t, Key::Escape, false)));
    assert!(!f.controller.annotations.drawing);
    f.drag((100.0, 100.0), (220.0, 180.0), LEFT, NONE);
    assert!(f.layer.is_empty());
}

#[test]
fn the_menu_deletes_one_or_the_selection() {
    let mut f = Fixture::new();
    let id = add_shape(&mut f, -200, -200);
    let menu = menu_at(&mut f, (200.0, 100.0));
    assert_eq!(choose(&mut f, &menu, "Properties"), Effect::None);
    assert_eq!(f.controller.properties.take().map(|r| (r.id, r.new)), Some((id, false)));
    assert_eq!(choose(&mut f, &menu, "Delete"), Effect::None);
    assert!(f.layer.is_empty());

    let id = add_shape(&mut f, -200, -200);
    f.controller.selected = BTreeSet::from([f.first]);
    f.controller.annotations.selected = BTreeSet::from([id]);
    let menu = menu_at(&mut f, (200.0, 100.0));
    assert_eq!(choose(&mut f, &menu, "Delete selection"), Effect::DeleteSelection);
    assert!(f.controller.can_delete());
    f.controller.delete_selection(&mut f.session, &mut f.layer);
    assert!(f.layer.is_empty());
    assert!(f.session.graph().node(f.first).is_none());
}

#[test]
fn a_double_click_asks_for_the_properties() {
    let mut f = Fixture::new();
    let id = add_shape(&mut f, -200, -200);
    f.act(|c, t| c.double_click(t, pos2(200.0, 100.0)));
    assert_eq!(f.controller.properties.take().map(|r| r.id), Some(id));
    f.act(|c, t| c.double_click(t, pos2(700.0, 100.0)));
    assert_eq!(f.controller.properties, None);
}

#[test]
fn copy_cut_and_paste_take_the_annotations() {
    let mut f = Fixture::new();
    let id = add_shape(&mut f, -200, -200);
    let other = add_shape(&mut f, -100, -200);
    f.controller.selected = BTreeSet::from([f.first]);
    f.controller.annotations.selected = BTreeSet::from([id, other]);
    let original = f.layer.to_vec();

    let text = f.controller.copy(&mut f.session, &mut f.layer, true).unwrap();
    assert!(f.layer.is_empty());
    assert!(f.session.graph().node(f.first).is_none());

    f.act(|c, t| {
        // Graph (0, 144).
        c.mouse_move(t, pos2(400.0, 444.0));
        assert!(c.paste(t, &text));
    });
    // Centred on the pointer, keeping their distance, and selected.
    let mut expected = original;
    for annotation in &mut expected {
        annotation.translate(150, 344);
    }
    assert_eq!(f.layer.to_vec(), expected);
    let ids: BTreeSet<_> = f.layer.iter().map(|(id, _)| id).collect();
    assert_eq!(f.controller.annotations.selected, ids);
    assert_eq!(f.controller.selected.len(), 1);
}
