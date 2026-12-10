//! The "Mark node completed" menu entries.

use foreskin_graph::quality::RecipeQualityPair;
use foreskin_graph::session::PasteSelection;

use super::*;
use crate::canvas::interact::menu::{self, Entry, Place};

/// A node of every kind, which needs Space Age.
fn every_kind() -> (Session, [NodeId; 6]) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/presets");
    let options = LoadOptions {
        load_icons: false,
        filter_recipes: true,
    };
    let preset = Preset::new("Factorio 2.0 Space Age", dir);
    let data = load_preset(&preset, options, |_, _| {}).unwrap();
    let quality = data.default_quality();
    let item = |name: &str| data.items().get(name).copied().unwrap();
    let iron = ItemQualityPair::new(item("iron-plate"), quality);
    let fruit = ItemQualityPair::new(item("yumako"), quality);
    let spoiled = data[fruit.item].spoil_result.unwrap();
    let process = data[item("yumako-seed")].plant_result.unwrap();
    let recipe = data.recipes().get("iron-gear-wheel").copied().unwrap();
    let recipe = RecipeQualityPair::new(recipe, quality);

    let mut graph = Graph::new();
    graph.default_assembler_quality = Some(quality);
    let mut session = Session::new(graph, Arc::new(data));
    let at = Point::new(0, 0);
    let ids = [
        session.create_supplier_node(iron, at),
        session.create_consumer_node(iron, at),
        session.create_passthrough_node(iron, at),
        session.create_recipe_node(recipe, at).unwrap(),
        session.create_spoil_node(fruit, spoiled, at),
        session.create_plant_node(process, quality, at).unwrap(),
    ];
    (session, ids)
}

/// The completion entries of the menu of `id`, with what they do.
fn offered(session: &Session, id: NodeId, selected: &BTreeSet<NodeId>) -> Vec<(&'static str, Action)> {
    menu::entries(session, Place::Node(id), selected, "")
        .into_iter()
        .filter_map(|entry| match entry {
            Entry::Item { label, action, .. } if label.ends_with("completed") => Some((label, action)),
            _ => None,
        })
        .collect()
}

fn choose(session: &mut Session, selected: &mut BTreeSet<NodeId>, action: Action) {
    let at = (Pos2::ZERO, Point::new(0, 0));
    menu::perform(session, selected, PasteSelection::default(), action, at);
}

fn completed(session: &Session, ids: &[NodeId]) -> Vec<bool> {
    ids.iter()
        .map(|&id| session.graph().node(id).unwrap().is_completed())
        .collect()
}

#[test]
fn every_node_kind_is_marked_and_unmarked() {
    let (mut session, ids) = every_kind();
    let mut selected = BTreeSet::new();
    for id in ids {
        for (label, done) in [("Mark node completed", true), ("Unmark node completed", false)] {
            let entries = offered(&session, id, &selected);
            assert_eq!(entries, [(label, Action::Completed(vec![id], done))]);
            choose(&mut session, &mut selected, entries[0].1.clone());
            assert_eq!(completed(&session, &[id]), [done]);
        }
    }
}

#[test]
fn a_selection_is_marked_as_the_clicked_node_would_be() {
    let (mut session, ids) = every_kind();
    let mut selected = BTreeSet::from(ids);
    // One is done already: marking the others from another node keeps it done.
    session.set_completed(&ids[1..2], true);

    let entries = offered(&session, ids[0], &selected);
    let labels: Vec<_> = entries.iter().map(|(label, _)| *label).collect();
    assert_eq!(labels, ["Mark node completed", "Mark selected nodes completed"]);
    choose(&mut session, &mut selected, entries[1].1.clone());
    assert_eq!(completed(&session, &ids), [true; 6]);

    let entries = offered(&session, ids[0], &selected);
    let labels: Vec<_> = entries.iter().map(|(label, _)| *label).collect();
    assert_eq!(labels, ["Unmark node completed", "Unmark selected nodes completed"]);
    choose(&mut session, &mut selected, entries[1].1.clone());
    assert_eq!(completed(&session, &ids), [false; 6]);

    // A node outside the selection only offers itself.
    let others = BTreeSet::from([ids[1], ids[2]]);
    assert_eq!(offered(&session, ids[0], &others).len(), 1);
}
