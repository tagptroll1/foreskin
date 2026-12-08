//! `ErrorNoticeElement`: the warning sign on a node's corner; hovering it lists the issues.

use foreskin_graph::nodes::{NodeState, Point};
use foreskin_graph::session::NodeView;

use crate::canvas::Scene;
use crate::canvas::layout::{NodeLayout, contains};
use crate::canvas::tooltip::Tip;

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
    // C# also appends a click-to-autoresolve hint when an issue starts with '>'; it is left
    // out until clicking the notice is ported (see docs/porting.md).
    let text: String = issues.iter().map(|issue| format!("{issue}\n")).collect();
    let anchor = Point::new(area.x + area.width / 2, area.y + area.height);
    Some(Tip::below(anchor, text.trim_end().to_string()))
}
