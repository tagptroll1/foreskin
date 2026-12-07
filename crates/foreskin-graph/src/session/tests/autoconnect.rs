//! `GraphAutoconnectTests` and the selection variants of the node menu.

use super::{ORIGIN, session, view};
use crate::links::LinkType;
use crate::nodes::Point;
use crate::test_util::TestContext;

#[test]
fn links_a_supplier_to_a_consumer() {
    let mut ctx = TestContext::new();
    let plate = ctx.item("plate");
    let mut session = session(ctx);
    session.create_supplier_node(plate, ORIGIN);
    let consumer = session.create_consumer_node(plate, Point::new(100, 0));

    assert_eq!(session.autoconnect(), 1);

    assert_eq!(view(&session, consumer).inputs[0].links.len(), 1);
    assert_eq!(session.graph().links().count(), 1);
}

#[test]
fn does_not_connect_a_passthrough_to_itself() {
    let mut ctx = TestContext::new();
    let wire = ctx.item("wire");
    let mut session = session(ctx);
    session.create_passthrough_node(wire, ORIGIN);

    assert_eq!(session.autoconnect(), 0);
    assert_eq!(session.graph().links().count(), 0);
}

#[test]
fn prefers_the_nearest_supplier() {
    let mut ctx = TestContext::new();
    let gear = ctx.item("gear");
    let mut session = session(ctx);
    session.create_supplier_node(gear, ORIGIN);
    let near = session.create_supplier_node(gear, Point::new(50, 0));
    let consumer = session.create_consumer_node(gear, Point::new(100, 0));

    assert_eq!(session.autoconnect(), 1);

    let link = session.graph().links().next().expect("link");
    assert_eq!((link.supplier(), link.consumer()), (near, consumer));
}

#[test]
fn a_selection_only_connects_within_itself() {
    let mut ctx = TestContext::new();
    let gear = ctx.item("gear");
    let mut session = session(ctx);
    session.create_supplier_node(gear, Point::new(90, 0));
    let selected = session.create_supplier_node(gear, ORIGIN);
    let consumer = session.create_consumer_node(gear, Point::new(100, 0));

    assert_eq!(session.autoconnect_selected(&[selected, consumer], LinkType::Output), 1);

    let link = session.graph().links().next().expect("link");
    assert_eq!((link.supplier(), link.consumer()), (selected, consumer));
    assert_eq!(session.autoconnect_selected(&[selected, consumer], LinkType::Input), 0);
}
