//! Right click and right drag remove the planned entities under the pointer, as on the
//! Factorio map. Built entities, ports and links are not touched.

use foreskin_map::geometry::Position;
use foreskin_map::plan::{Plan, PlanId};

use super::{Edit, Planner, Tool};

/// The longest step between two samples of a pointer path, in tiles.
const STEP: f64 = 0.5;

/// Points from `from` to `to` at most [`STEP`] apart, both ends included.
fn sample(from: Position, to: Position) -> Vec<Position> {
    let length = (to.x - from.x).hypot(to.y - from.y);
    let steps = (length / STEP).ceil().max(1.0) as usize;
    (0..=steps)
        .map(|i| {
            let t = i as f64 / steps as f64;
            Position::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t)
        })
        .collect()
}

/// The planned entities along the path, each once, in the order met.
fn crossed(plan: &Plan, surface: &str, from: Position, to: Position) -> Vec<PlanId> {
    let mut found = Vec::new();
    for point in sample(from, to) {
        if let Some(id) = plan.entity_at(surface, point)
            && !found.contains(&id)
        {
            found.push(id);
        }
    }
    found
}

impl Planner {
    /// Removes the planned entities the pointer passed from `from` to `to`. `None`: there were
    /// none; else whether the plan changed (a refusal is on the status line).
    pub(super) fn remove_along(&mut self, edit: &mut Edit<'_>, from: Position, to: Position) -> Option<bool> {
        let ids = crossed(edit.plan, edit.site.surface, from, to);
        if ids.is_empty() {
            return None;
        }
        let result = edit.apply(|plan, site| plan.delete(site.surface, &ids));
        let removed = self.report(result).is_some();
        if removed {
            self.selection.retain(|id| !ids.contains(id));
        }
        self.drag = None;
        Some(removed)
    }

    /// A right drag begins at `at`: it is one undo step until [`Planner::remove_end`].
    pub(super) fn remove_begin(&mut self, at: Position) {
        self.removing = Some(at);
        self.history_begin_group();
    }

    /// The pointer is at `to`: removes what it passed since the last call.
    pub(super) fn remove_drag(&mut self, edit: &mut Edit<'_>, to: Position) -> bool {
        let from = self.removing.replace(to).unwrap_or(to);
        self.remove_along(edit, from, to).unwrap_or(false)
    }

    /// Ends the right drag, if one is on; safe to call every frame.
    pub(super) fn remove_end(&mut self) {
        if self.removing.take().is_some() {
            self.history_end_group();
        }
    }

    /// A right click at `at`: removes the planned entity there, else puts the tool down, else
    /// (Select tool) asks for the link menu.
    pub(super) fn right_click(&mut self, edit: &mut Edit<'_>, at: Position) -> RightClick {
        match self.remove_along(edit, at, at) {
            Some(true) => RightClick::Removed,
            Some(false) => RightClick::Refused,
            None if self.tool != Tool::Select => {
                self.escape();
                RightClick::PutDown
            }
            None => RightClick::LinkMenu,
        }
    }
}

/// What a right click did.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum RightClick {
    Removed,
    Refused,
    PutDown,
    /// The caller opens the link menu under the pointer.
    LinkMenu,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_are_close_and_include_both_ends() {
        let points = sample(Position::new(0.0, 0.0), Position::new(10.0, 0.0));
        assert_eq!(points.first(), Some(&Position::new(0.0, 0.0)));
        assert_eq!(points.last(), Some(&Position::new(10.0, 0.0)));
        assert!(points.windows(2).all(|pair| pair[1].x - pair[0].x <= STEP + 1e-9));
        assert_eq!(sample(Position::new(1.0, 1.0), Position::new(1.0, 1.0)).len(), 2);
    }
}
