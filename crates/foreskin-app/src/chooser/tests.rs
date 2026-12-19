//! Opening choosers for the canvas's requests and what picking adds.

use std::sync::Arc;

use eframe::egui::pos2;
use foreskin_data::model::FRange;
use foreskin_graph::graph::Graph;
use foreskin_graph::nodes::{NodeDirection, NodeId, Point};
use foreskin_graph::session::{Grid, Session};

use super::test_support::{item, recipe, vanilla};
use super::*;
use crate::canvas::style::Detail;

fn session() -> Session {
    let data = vanilla();
    let mut graph = Graph::new();
    graph.default_assembler_quality = Some(data.default_quality());
    Session::new(graph, Arc::new(data))
}

fn metrics() -> Metrics {
    Metrics {
        grid: Grid::default(),
        round_assemblers: false,
        detail: Detail::Low,
        badge_rows: Default::default(),
    }
}

fn pair(session: &Session, name: &str) -> ItemQualityPair {
    let data = session.data();
    ItemQualityPair::new(item(data, name), data.default_quality())
}

fn recipe_request(item: Option<ItemQualityPair>, connect: Connect) -> ChooserRequest {
    ChooserRequest::Recipe {
        screen: pos2(10.0, 10.0),
        location: Point::new(100, 200),
        item,
        temperature: FRange::ignored(),
        connect,
        direction: NodeDirection::Up,
        offset_to_tabs: connect != Connect::Disconnected,
    }
}

fn node_ids(session: &Session) -> Vec<NodeId> {
    session.node_views(false).iter().map(|node| node.id).collect()
}

fn location(session: &Session, id: NodeId) -> Point {
    session.graph().node(id).unwrap().location
}

#[test]
fn add_item_asks_for_the_item_then_for_a_recipe() {
    let mut session = session();
    let mut choosers = Choosers::default();
    let settings = Settings::default();
    let request = ChooserRequest::Item {
        screen: pos2(15.0, 15.0),
        location: Point::new(100, 200),
    };
    choosers.open(&mut session, request, &settings, metrics(), false);
    assert!(matches!(
        choosers.current().map(|c| &c.kind),
        Some(Kind::Items { origin: None })
    ));

    let plate = item(session.data(), "iron-plate");
    choosers.pick_item(&mut session, plate, &settings, metrics(), false);
    let chooser = choosers.current().unwrap();
    assert!(matches!(chooser.kind, Kind::Recipes(c) if c.source && c.passthrough && c.output));
    assert_eq!(chooser.placement.item, Some(pair(&session, "iron-plate")));
    assert!(node_ids(&session).is_empty());

    choosers.pick(&mut session, Pick::Source, &settings, metrics(), false);
    assert!(!choosers.is_open());
    let nodes = node_ids(&session);
    assert_eq!(nodes.len(), 1);
    assert_eq!(location(&session, nodes[0]), Point::new(100, 200));
}

#[test]
fn ctrl_makes_a_passthrough_of_the_picked_item() {
    let mut session = session();
    let mut choosers = Choosers::default();
    let settings = Settings::default();
    let plate = pair(&session, "iron-plate");
    let request = recipe_request(Some(plate), Connect::Disconnected);
    choosers.open(&mut session, request, &settings, metrics(), true);
    assert!(!choosers.is_open());
    assert_eq!(node_ids(&session).len(), 1);
    // Without an item there is nothing to pass through.
    choosers.open(
        &mut session,
        recipe_request(None, Connect::Disconnected),
        &settings,
        metrics(),
        true,
    );
    assert!(!choosers.is_open());
    assert_eq!(node_ids(&session).len(), 1);
}

#[test]
fn shift_keeps_the_chooser_open_and_puts_the_next_node_beside() {
    let mut session = session();
    let mut choosers = Choosers::default();
    let settings = Settings::default();
    let request = recipe_request(None, Connect::Disconnected);
    choosers.open(&mut session, request, &settings, metrics(), false);
    let gear = recipe(session.data(), "iron-gear-wheel");
    choosers.pick_recipe(&mut session, gear, &settings, metrics(), true);
    assert!(choosers.is_open());
    choosers.pick_recipe(&mut session, gear, &settings, metrics(), false);
    assert!(!choosers.is_open());

    let nodes = node_ids(&session);
    assert_eq!(nodes.len(), 2);
    let (first, second) = (location(&session, nodes[0]), location(&session, nodes[1]));
    assert_eq!(first, Point::new(100, 200));
    assert!(second.x > first.x);
    assert_eq!(second.y, first.y);
}

#[test]
fn a_dragged_link_gets_a_linked_node_at_tab_level() {
    let mut session = session();
    let mut choosers = Choosers::default();
    let settings = Settings::default();
    let plate = pair(&session, "iron-plate");
    let origin = session.create_supplier_node(plate, Point::new(0, 0));
    let request = recipe_request(Some(plate), Connect::Consumer(origin));
    choosers.open(&mut session, request, &settings, metrics(), false);
    choosers.pick(&mut session, Pick::Output, &settings, metrics(), false);

    assert_eq!(session.link_views().len(), 1);
    let added = node_ids(&session).into_iter().find(|&id| id != origin).unwrap();
    let at = location(&session, added);
    // Going up, a consumer's inputs are at its bottom, so it moves up.
    assert_eq!(at.x, 100);
    assert!(at.y < 200);
}

#[test]
fn right_click_enables_and_disables_a_recipe() {
    let mut session = session();
    let mut choosers = Choosers::default();
    let gear = recipe(session.data(), "iron-gear-wheel");
    choosers.toggle_recipe(&mut session, gear);
    assert!(!session.data()[gear].enabled());
    choosers.toggle_recipe(&mut session, gear);
    assert!(session.data()[gear].enabled());
}
