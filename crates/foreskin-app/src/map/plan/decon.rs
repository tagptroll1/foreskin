//! The deconstruction planner in hand (Alt+D or the Build panel button): a left drag draws a
//! box and every planned entity it reaches is removed on release, as one undo step; a click
//! removes the one under the pointer. Built entities, ports and links are not touched.

use foreskin_map::geometry::Position;
use foreskin_map::plan::PlanId;

use super::{Drag, Edit, Planner, Tool, spanned};

impl Planner {
    /// Alt+D and the panel button: takes the tool up, or puts it down if it is in hand.
    pub(super) fn toggle_decon(&mut self) {
        self.tool = if self.tool == Tool::Decon {
            Tool::Select
        } else {
            Tool::Decon
        };
        self.selection.clear();
        self.drag = None;
        self.status = None;
        self.belts.forget();
    }

    /// Whether the tool is in hand.
    pub(super) fn holds_decon(&self) -> bool {
        self.tool == Tool::Decon
    }

    /// A left drag begins with the tool in hand.
    pub(super) fn decon_press(&mut self, point: Position) {
        self.status = None;
        self.drag = Some(Drag::Decon { from: point, to: point });
    }

    /// The drag ends at `point`: removes what the box reaches. Without a drag it is a click.
    pub(super) fn decon_release(&mut self, edit: &mut Edit<'_>, point: Position) -> bool {
        match self.drag.take() {
            Some(Drag::Decon { from, .. }) => self.decon_box(edit, from, point),
            _ => self.decon_box(edit, point, point),
        }
    }

    /// Removes the planned entities the box from `from` to `to` reaches; nothing there is no
    /// change.
    pub(super) fn decon_box(&mut self, edit: &mut Edit<'_>, from: Position, to: Position) -> bool {
        let ids = edit.plan.entities_in(edit.site.surface, spanned(from, to));
        if ids.is_empty() {
            return false;
        }
        let result = edit.apply(|plan, site| plan.delete(site.surface, &ids));
        let removed = self.report(result).is_some();
        if removed {
            self.selection.retain(|id| !ids.contains(id));
        }
        removed
    }

    /// What the box being dragged would remove, to be drawn red.
    pub(super) fn decon_marked(&self, plan: &foreskin_map::plan::Plan, surface: &str) -> Vec<PlanId> {
        match self.drag {
            Some(Drag::Decon { from, to }) => plan.entities_in(surface, spanned(from, to)),
            _ => Vec::new(),
        }
    }
}
