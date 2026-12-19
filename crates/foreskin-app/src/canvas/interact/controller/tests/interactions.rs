//! Link dragging, context menus and the clipboard.

use foreskin_graph::links::LinkType;
use foreskin_graph::nodes::{CarrierKind, NodeDirection, NodeKind, NodeState};
use foreskin_graph::quality::{BeaconQualityPair, ModuleQualityPair, RecipeQualityPair};
use foreskin_graph::session::{Connect, ModuleTarget};

use super::*;
use crate::canvas::interact::menu::{Action, Entry, Menu};

const RIGHT: PointerButton = PointerButton::Secondary;
const OUT: LinkType = LinkType::Output;
const IN: LinkType = LinkType::Input;

fn item(f: &Fixture) -> ItemQualityPair {
    let data = f.session.data();
    let item = data.items().get("iron-plate").copied().unwrap();
    ItemQualityPair::new(item, data.default_quality())
}

fn screen(f: &Fixture, point: Point) -> Pos2 {
    f.view.graph_to_screen(point.x as f32, point.y as f32)
}

fn tab(f: &Fixture, id: NodeId, side: LinkType) -> Pos2 {
    let view = f.session.node_view(id, false).unwrap();
    let layout = NodeLayout::new(&view);
    screen(f, layout.tab(side, item(f)).unwrap().center)
}

/// Presses on the tab and moves to `to`, without letting go.
fn pull(f: &mut Fixture, id: NodeId, side: LinkType, to: Point, modifiers: Modifiers) {
    let (from, to) = (tab(f, id, side), screen(f, to));
    f.act(|c, t| {
        c.mouse_down(t, from, LEFT, modifiers);
        c.mouse_move(t, from + vec2(0.0, -10.0));
        c.mouse_move(t, to);
        c.update_link(t, modifiers.command);
    });
}

fn nodes(f: &Fixture) -> Vec<NodeId> {
    f.session.graph().nodes().map(|n| n.id()).collect()
}

fn links(f: &Fixture) -> Vec<(NodeId, NodeId)> {
    let links = f.session.graph().links();
    links.map(|l| (l.supplier(), l.consumer())).collect()
}

fn labels(entries: &[Entry]) -> Vec<&'static str> {
    entries
        .iter()
        .map(|entry| match entry {
            Entry::Item { label, .. }
            | Entry::Check { label, .. }
            | Entry::Choice { label, .. }
            | Entry::Submenu { label, .. } => *label,
            Entry::Separator => "-",
        })
        .collect()
}

#[test]
fn releasing_on_a_compatible_node_links() {
    let mut f = Fixture::new();
    let consumer = f.session.create_consumer_node(item(&f), Point::new(0, -240));
    let (first, second) = (f.first, f.second);

    // Another supplier cannot take the link.
    pull(&mut f, first, OUT, Point::new(480, 0), NONE);
    assert_eq!(f.controller.link().unwrap().target, None);
    let over = screen(&f, Point::new(0, -240));
    f.act(|c, t| c.mouse_move(t, over));
    assert_eq!(f.controller.link().unwrap().target, Some(consumer));
    assert!(f.controller.busy());
    assert!(!f.controller.can_delete());
    f.release(over, LEFT, NONE);
    assert!(f.controller.link().is_none());
    assert_eq!(links(&f), [(first, consumer)]);
    assert_eq!(f.location(first), Point::new(0, 0));
    assert_eq!(nodes(&f), [first, second, consumer]);
}

#[test]
fn releasing_on_empty_space_asks_for_a_chooser() {
    let mut f = Fixture::new();
    let first = f.first;
    pull(&mut f, first, OUT, Point::new(240, -240), NONE);
    let at = screen(&f, Point::new(240, -240));
    f.release(at, LEFT, NONE);
    assert_eq!(nodes(&f).len(), 2);
    let Some(ChooserRequest::Recipe {
        connect,
        direction,
        location,
        item: dragged,
        ..
    }) = f.controller.chooser
    else {
        panic!("no chooser request");
    };
    assert_eq!(connect, Connect::Consumer(first));
    assert_eq!(direction, NodeDirection::Up);
    assert_eq!(location, Point::new(240, -240));
    assert_eq!(dragged, Some(item(&f)));
}

#[test]
fn right_press_cancels_the_link() {
    let mut f = Fixture::new();
    let first = f.first;
    pull(&mut f, first, OUT, Point::new(240, -240), NONE);
    let at = screen(&f, Point::new(240, -240));
    f.act(|c, t| c.mouse_down(t, at, RIGHT, NONE));
    assert!(f.controller.link().is_none());
    assert!(f.controller.chooser.is_none());
}

#[test]
fn ctrl_release_makes_a_passthrough_turned_by_smart_direction() {
    for (end, expected, direction) in [
        // Ahead of the output: same direction, placed with its input at the pointer.
        (Point::new(240, -240), Point::new(240, -288), NodeDirection::Up),
        // Behind it: a U turn.
        (Point::new(240, 240), Point::new(240, 288), NodeDirection::Down),
    ] {
        let mut f = Fixture::new();
        let first = f.first;
        pull(&mut f, first, OUT, end, CTRL);
        let at = screen(&f, end);
        f.release(at, LEFT, CTRL);
        let added = nodes(&f)[2];
        let node = f.session.graph().node(added).unwrap();
        assert!(matches!(node.kind(), NodeKind::Passthrough(_)));
        assert_eq!(node.location, expected);
        assert_eq!(node.direction, direction);
        assert_eq!(links(&f), [(first, added)]);
        assert!(f.controller.chooser.is_none());
    }
}

#[test]
fn ctrl_release_over_several_passthroughs_makes_a_bus() {
    let mut f = Fixture::new();
    let a = f.session.create_passthrough_node(item(&f), Point::new(0, 240));
    let b = f.session.create_passthrough_node(item(&f), Point::new(240, 240));
    f.controller.selected = BTreeSet::from([a, b]);
    pull(&mut f, a, OUT, Point::new(0, 48), CTRL);
    // The pointer is over empty space.
    let end = Point::new(-240, 120);
    let at = screen(&f, end);
    f.act(|c, t| {
        c.mouse_move(t, at);
        c.update_link(t, true);
    });
    assert_eq!(f.controller.link().unwrap().bus, [b]);
    // Letting go of Ctrl drops the bus, holding it again brings it back.
    f.act(|c, t| c.update_link(t, false));
    assert!(f.controller.link().unwrap().bus.is_empty());
    f.release(at, LEFT, CTRL);

    let added: Vec<NodeId> = f.controller.selected.iter().copied().collect();
    assert_eq!(added.len(), 2);
    assert_eq!(links(&f), [(a, added[0]), (b, added[1])]);
    // Moved as far as the dragged one, then by half a node towards the flow.
    assert_eq!(f.location(added[0]), Point::new(-240, 72));
    assert_eq!(f.location(added[1]), Point::new(0, 72));
}

#[test]
fn right_click_menus() {
    let mut f = Fixture::new();
    let (first, second) = (f.first, f.second);
    let consumer = f.session.create_consumer_node(item(&f), Point::new(0, -240));
    let open = |f: &mut Fixture, at: Pos2| {
        f.act(|c, t| c.mouse_down(t, at, RIGHT, NONE));
        f.release(at, RIGHT, NONE);
        let request = f.controller.menu_request.take().unwrap();
        f.controller.open_menu(&f.session, request, "")
    };

    let at = screen(&f, Point::new(200, 100));
    let menu = open(&mut f, at).unwrap();
    assert_eq!(
        labels(&menu.entries),
        ["Add Item", "Add Recipe", "-", "Add Text", "Add Shape"]
    );

    let at = screen(&f, Point::new(0, 0));
    let menu = open(&mut f, at).unwrap();
    assert_eq!(
        labels(&menu.entries),
        [
            "Delete node",
            "-",
            "Flip node",
            "-",
            "Mark node completed",
            "-",
            "Copy key node status",
            "-",
            "Summarize node",
        ]
    );

    f.controller.selected = BTreeSet::from([first, second, consumer]);
    let menu = open(&mut f, at).unwrap();
    assert_eq!(
        labels(&menu.entries),
        [
            "Delete node",
            "Delete selected nodes",
            "-",
            "Flip node",
            "Flip selected nodes",
            "-",
            "Clear selection",
            "-",
            "Auto-connect disconnected inputs",
            "Auto-connect disconnected outputs",
            "-",
            "Mark node completed",
            "Mark selected nodes completed",
            "-",
            "Copy key node status",
            "-",
            "Summarize selection",
        ]
    );
    let Entry::Item { action, .. } = menu.entries[8].clone() else {
        panic!("not an item");
    };
    f.controller.choose(&mut f.session, &mut f.layer, &menu, action);
    assert_eq!(links(&f), [(first, consumer)]);

    // The last entry asks the main window to summarize the whole selection.
    let Some(Entry::Item { action, .. }) = menu.entries.last().cloned() else {
        panic!("not an item");
    };
    assert_eq!(action, Action::Summarize(vec![first, second, consumer]));
    f.controller.choose(&mut f.session, &mut f.layer, &menu, action);
    assert_eq!(f.controller.summarize.take(), Some(vec![first, second, consumer]));

    // A node outside the selection is summarized alone.
    let outside = f.session.create_consumer_node(item(&f), Point::new(0, 480));
    let entries = menu::entries(&f.session, Place::Node(outside), &f.controller.selected, "");
    let Some(Entry::Item { label, action, .. }) = entries.last().cloned() else {
        panic!("not an item");
    };
    assert_eq!(label, "Summarize node");
    assert_eq!(action, Action::Summarize(vec![outside]));

    // The tab menu deletes that tab's links.
    let at = tab(&f, consumer, IN);
    let menu = open(&mut f, at).unwrap();
    assert_eq!(labels(&menu.entries), ["Delete connections", "-", "Belt", "Inserter"]);
    let Entry::Item { action, enabled, .. } = menu.entries[0].clone() else {
        panic!("not an item");
    };
    assert!(enabled);
    f.controller.choose(&mut f.session, &mut f.layer, &menu, action);
    assert!(links(&f).is_empty());
}

/// The choices of the submenu at `index` of the menu, with whether each is marked.
fn choices(menu: &Menu, index: usize) -> Vec<(&'static str, bool)> {
    let Entry::Submenu { entries, .. } = &menu.entries[index] else {
        panic!("not a submenu");
    };
    entries
        .iter()
        .map(|entry| match entry {
            Entry::Choice { label, selected, .. } => (*label, *selected),
            _ => panic!("not a choice"),
        })
        .collect()
}

fn choose_in(f: &mut Fixture, menu: &Menu, index: usize, label: &str) {
    let Entry::Submenu { entries, .. } = &menu.entries[index] else {
        panic!("not a submenu");
    };
    let action = entries.iter().find_map(|entry| match entry {
        Entry::Choice { label: l, action, .. } if *l == label => Some(action.clone()),
        _ => None,
    });
    f.controller
        .choose(&mut f.session, &mut f.layer, menu, action.expect("choice"));
}

fn open(f: &mut Fixture, at: Pos2) -> Option<Menu> {
    f.act(|c, t| c.mouse_down(t, at, RIGHT, NONE));
    f.release(at, RIGHT, NONE);
    let request = f.controller.menu_request.take().unwrap();
    f.controller.open_menu(&f.session, request, "")
}

fn carrier(f: &Fixture, id: NodeId, kind: CarrierKind) -> Option<String> {
    let node = f.session.graph().node(id)?;
    node.carrier_override(OUT, item(f))?.name(kind).map(str::to_string)
}

#[test]
fn tab_menu_picks_a_belt_or_inserter_for_that_tab_only() {
    let mut f = Fixture::new();
    let (first, second) = (f.first, f.second);
    let at = tab(&f, first, OUT);
    let menu = open(&mut f, at).unwrap();
    assert_eq!(labels(&menu.entries), ["Delete connections", "-", "Belt", "Inserter"]);
    // Vanilla has no turbo belt and no stack inserter.
    assert_eq!(
        choices(&menu, 2),
        [
            ("Default", true),
            ("Yellow belt", false),
            ("Red belt", false),
            ("Blue belt", false)
        ]
    );
    let inserters: Vec<&str> = choices(&menu, 3).iter().map(|c| c.0).collect();
    assert_eq!(
        inserters,
        [
            "Default",
            "Inserter",
            "Long-handed inserter",
            "Fast inserter",
            "Bulk inserter",
            "Burner inserter"
        ]
    );

    choose_in(&mut f, &menu, 2, "Blue belt");
    choose_in(&mut f, &menu, 3, "Fast inserter");
    assert_eq!(
        carrier(&f, first, CarrierKind::Belt).as_deref(),
        Some("express-transport-belt")
    );
    assert_eq!(
        carrier(&f, first, CarrierKind::Inserter).as_deref(),
        Some("fast-inserter")
    );
    assert_eq!(carrier(&f, second, CarrierKind::Belt), None);
    assert!(f.session.graph().node(second).unwrap().carrier_overrides().is_empty());
    let node = f.session.node_view(first, false).unwrap();
    assert_eq!(node.outputs[0].belt_override.as_deref(), Some("express-transport-belt"));

    // Reopened, the choices are marked.
    let menu = open(&mut f, at).unwrap();
    assert!(choices(&menu, 2).contains(&("Blue belt", true)));
    assert!(choices(&menu, 2).contains(&("Default", false)));
    assert!(choices(&menu, 3).contains(&("Fast inserter", true)));

    choose_in(&mut f, &menu, 2, "Default");
    assert_eq!(carrier(&f, first, CarrierKind::Belt), None);
    assert_eq!(
        carrier(&f, first, CarrierKind::Inserter).as_deref(),
        Some("fast-inserter")
    );
    choose_in(&mut f, &menu, 3, "Default");
    assert!(f.session.graph().node(first).unwrap().carrier_overrides().is_empty());
}

#[test]
fn a_fluid_tab_menu_has_no_carriers() {
    let mut f = Fixture::new();
    let data = f.session.data();
    let water = ItemQualityPair::new(data.items().get("water").copied().unwrap(), data.default_quality());
    let node = f.session.create_supplier_node(water, Point::new(0, 480));
    let entries = menu::entries(&f.session, Place::Tab(node, OUT, water), &BTreeSet::new(), "");
    assert_eq!(labels(&entries), ["Delete connections"]);
}

#[test]
fn passthrough_menu_toggles_simple_draw() {
    let mut f = Fixture::new();
    let a = f.session.create_passthrough_node(item(&f), Point::new(0, 240));
    let entries = menu::entries(&f.session, Place::Node(a), &BTreeSet::new(), "");
    let found = labels(&entries);
    assert!(found.contains(&"Simple-draw node") || found.contains(&"Dont simple-draw node"));
}

#[test]
fn recipe_menu_copies_and_pastes_options() {
    let mut f = Fixture::new();
    let data = f.session.data();
    let recipe = data.recipes().get("iron-gear-wheel").copied().unwrap();
    let recipe = foreskin_graph::quality::RecipeQualityPair::new(recipe, data.default_quality());
    let node = f.session.create_recipe_node(recipe, Point::new(0, 240)).unwrap();
    let copied = f.session.copy_node_options(node).unwrap();
    let entries = menu::entries(&f.session, Place::Node(node), &BTreeSet::new(), &copied);
    let found = labels(&entries);
    for label in [
        "Apply default assembler(s)",
        "Apply default modules",
        "Assembler",
        "Paste selected options",
        "Copy this assembler's options",
    ] {
        assert!(found.contains(&label), "{label} in {found:?}");
    }
    // A node outside the selection only offers copying.
    let other = BTreeSet::from([f.first]);
    let entries = menu::entries(&f.session, Place::Node(node), &other, &copied);
    let found = labels(&entries);
    assert!(!found.contains(&"Apply default modules"));
    assert!(found.contains(&"Copy this assembler's options"));
}

#[test]
fn clipboard_copies_cuts_and_pastes_the_selection() {
    let mut f = Fixture::new();
    f.controller.selected = BTreeSet::from([f.first]);
    let text = f.controller.copy(&mut f.session, &mut f.layer, false).unwrap();
    assert_eq!(nodes(&f).len(), 2);
    let cut = f.controller.copy(&mut f.session, &mut f.layer, true).unwrap();
    assert_eq!(cut, text);
    assert_eq!(nodes(&f), [f.second]);
    assert!(f.controller.selected.is_empty());

    f.act(|c, t| {
        c.mouse_move(t, pos2(400.0, 444.0));
        assert!(c.paste(t, &text));
        assert!(!c.paste(t, "not a graph"));
    });
    assert_eq!(nodes(&f).len(), 2);
    assert_eq!(f.location(nodes(&f)[1]), Point::new(0, 144));
    assert_eq!(f.controller.selected, BTreeSet::from([nodes(&f)[1]]));
}

#[test]
fn without_smart_direction_the_new_node_gets_the_default() {
    let mut f = Fixture::new();
    f.smart_direction = false;
    let first = f.first;
    // Behind the output, where smart direction would turn the node.
    let end = Point::new(240, 240);
    pull(&mut f, first, OUT, end, CTRL);
    let at = screen(&f, end);
    f.release(at, LEFT, CTRL);
    let node = f.session.graph().node(nodes(&f)[2]).unwrap();
    assert_eq!(node.direction, NodeDirection::Up);
    assert_eq!(node.location, Point::new(240, 192));
}

#[test]
fn a_plain_left_click_asks_for_the_editor() {
    let mut f = Fixture::new();
    f.click((400.0, 300.0), CTRL);
    assert_eq!(f.controller.edit, None);
    f.click((400.0, 300.0), NONE);
    assert_eq!(f.controller.edit.take(), Some(f.first));
    // Not after a drag, nor on empty space.
    f.drag((400.0, 300.0), (400.0, 400.0), LEFT, NONE);
    f.click((100.0, 100.0), NONE);
    assert_eq!(f.controller.edit, None);
}

#[test]
fn warning_sign_menu_and_left_click_resolve() {
    let mut f = Fixture::new();
    let data = f.session.data();
    let quality = data.default_quality();
    let recipe = data.recipes().get("iron-gear-wheel").copied().unwrap();
    let recipe = RecipeQualityPair::new(recipe, quality);
    let beacon = BeaconQualityPair::new(data.beacons().get("beacon").copied().unwrap(), quality);
    let module = data.modules().get("speed-module").copied().unwrap();
    let module = ModuleQualityPair::new(module, quality);
    let node = f.session.create_recipe_node(recipe, Point::new(0, 240)).unwrap();
    f.session
        .edit_recipe(node, |_, node, _| node.set_beacon(Some(beacon)))
        .unwrap();
    for _ in 0..9 {
        f.session.add_module(node, ModuleTarget::Beacon, module).unwrap();
    }
    let state = |f: &Fixture| f.session.graph().node(node).unwrap().state();
    assert_eq!(state(&f), NodeState::Error);

    let view = f.session.node_view(node, false).unwrap();
    let area = NodeLayout::new(&view).notice_bounds();
    let at = screen(&f, Point::new(area.x + area.width / 2, area.y + area.height / 2));
    f.act(|c, t| c.mouse_down(t, at, RIGHT, NONE));
    f.release(at, RIGHT, NONE);
    let request = f.controller.menu_request.take().unwrap();
    assert_eq!(request.place, Place::Notice(node));
    let menu = f.controller.open_menu(&f.session, request, "").unwrap();
    assert_eq!(labels(&menu.entries), ["Fix beacon modules"]);

    f.act(|c, t| c.mouse_down(t, at, LEFT, NONE));
    f.release(at, LEFT, NONE);
    assert_ne!(state(&f), NodeState::Error);
}
