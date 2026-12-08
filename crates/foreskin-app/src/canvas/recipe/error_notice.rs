//! `ErrorNoticeElement`: the warning sign on a node's corner; hovering it lists the issues.

use foreskin_graph::nodes::{NodeState, Point};
use foreskin_graph::session::NodeView;

use crate::canvas::Scene;
use crate::canvas::layout::{NodeLayout, contains};
use crate::canvas::tooltips::Tip;

pub fn draw(scene: &mut Scene, layout: &NodeLayout) {
    if layout.notice {
        let texture = scene.graphic("ErrorIcon.png", 64);
        scene.brush.image(texture, layout.notice_bounds());
    }
}

pub fn tip(view: &NodeView, layout: &NodeLayout, point: Point) -> Option<Tip> {
    let area = layout.notice_bounds();
    if !layout.notice || !contains(area, point) {
        return None;
    }
    let issues = match view.state {
        NodeState::Error => &view.errors,
        NodeState::Warning => &view.warnings,
        NodeState::Clean | NodeState::MissingLink => return None,
    };
    if issues.is_empty() {
        return None;
    }
    let mut text: String = issues.iter().map(|issue| format!("{issue}\n")).collect();
    // '>' starts an issue that can be solved.
    if issues.iter().any(|issue| issue.starts_with('>')) {
        text.push_str("\nLeft click to autoresolve.\nRight click for options.");
    }
    let anchor = Point::new(area.x + area.width / 2, area.y + area.height);
    Some(Tip::below(anchor, text.trim_end().to_string()))
}
