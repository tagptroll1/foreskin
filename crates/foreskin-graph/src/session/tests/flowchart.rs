//! The sample Space Age graph loads into a session and solves.

use std::path::PathBuf;
use std::sync::Arc;

use foreskin_data::load::{LoadOptions, Preset, load_preset};

use super::super::Session;
use crate::graph::Graph;
use crate::nodes::{NodeState, RateType};
use crate::save::read_viewer;

#[test]
fn flowchart_loads_and_solves_without_errors() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let preset = Preset::new("Factorio 2.0 Space Age", root.join("assets/presets"));
    let options = LoadOptions {
        load_icons: false,
        filter_recipes: true,
    };
    let data = load_preset(&preset, options, |_, _| {}).expect("bundled preset loads");
    let json = std::fs::read_to_string(root.join("tests/fixtures/Flowchart.fjson")).expect("fixture");
    let document = read_viewer(&json).expect("a viewer save");
    let mut session = Session::new(Graph::new(), Arc::new(data));

    session.open(&document).expect("loads");

    let views = session.node_views(false);
    assert_eq!(views.len(), document.graph.nodes.len());
    assert_eq!(session.link_views().len(), document.graph.links.len());
    assert!(!session.paused());
    assert!(session.solve_errors().is_empty(), "{:?}", session.solve_errors());
    for node in &views {
        assert_ne!(node.state, NodeState::Error, "{:?}: {:?}", node.id, node.errors);
    }
    let fixed: Vec<_> = views.iter().filter(|n| n.rate_type == RateType::Manual).collect();
    assert!(!fixed.is_empty());
    for node in fixed {
        let tolerance = 1e-4 * node.desired_rate.max(1.0);
        assert!(
            node.actual_rate >= node.desired_rate - tolerance,
            "{:?} reaches {} of {}",
            node.id,
            node.actual_rate,
            node.desired_rate
        );
    }
}
