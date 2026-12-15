//! The copy in hand, like a Factorio blueprint: Ctrl+C, Ctrl+X and Ctrl+V put it there, it
//! follows the pointer as a ghost with its centre on the pointer tile, R and F/G turn and flip
//! it, and each click places all of it.

use foreskin_map::geometry::Position;
use foreskin_map::plan::{Clipboard, Plan, PlanId, PlannedEntity, Site};

use super::{Edit, Planner, Tool};

impl Planner {
    /// Takes `copy` up as the tool.
    fn hold_copy(&mut self, copy: Clipboard) {
        self.tool = Tool::Paste(Box::new(copy));
        self.selection.clear();
        self.drag = None;
        self.status = None;
        self.belts.forget();
    }

    /// Whether a copy is in hand.
    pub(super) fn holds_copy(&self) -> bool {
        matches!(self.tool, Tool::Paste(_))
    }

    /// Ctrl+C: the selection goes in hand and as text for the system clipboard. Nothing
    /// selected: nothing happens.
    pub fn copy(&mut self, plan: &Plan) -> Option<String> {
        let copy = Clipboard::copy(plan, &self.surface, &self.selection)?;
        let text = copy.to_text();
        self.hold_copy(copy);
        Some(text)
    }

    /// Ctrl+X: like [`Planner::copy`], then the originals are deleted. Returns the text and
    /// whether the plan changed.
    pub fn cut(&mut self, edit: &mut Edit<'_>) -> (Option<String>, bool) {
        let Some(copy) = Clipboard::copy(edit.plan, &self.surface, &self.selection) else {
            return (None, false);
        };
        let text = copy.to_text();
        let deleted = self.delete(edit);
        // After the delete, which clears the selection and reports why it failed, if it did.
        let status = self.status.take();
        self.hold_copy(copy);
        self.status = status;
        (Some(text), deleted)
    }

    /// Ctrl+V: a copy of a plan goes in hand, nothing is placed yet. Other text is ignored.
    pub fn paste(&mut self, text: &str) {
        if let Some(copy) = Clipboard::from_text(text) {
            self.hold_copy(copy);
        }
    }

    /// R and Shift+R with a copy in hand: whether it was turned.
    pub(super) fn turn_copy(&mut self, back: bool) -> bool {
        let Tool::Paste(copy) = &mut self.tool else {
            return false;
        };
        **copy = if back { copy.rotated_back() } else { copy.rotated() };
        true
    }

    /// F (`horizontal`) and G with a copy in hand: whether it was flipped.
    pub(super) fn flip_copy(&mut self, horizontal: bool) -> bool {
        let Tool::Paste(copy) = &mut self.tool else {
            return false;
        };
        **copy = if horizontal {
            copy.flipped_horizontally()
        } else {
            copy.flipped_vertically()
        };
        true
    }

    /// What a click at `point` would put, and whether it may stand there.
    pub(super) fn copy_ghost(
        &self,
        plan: &Plan,
        site: Site<'_>,
        point: Position,
    ) -> Option<(Vec<PlannedEntity>, bool)> {
        let Tool::Paste(copy) = &self.tool else {
            return None;
        };
        let entries = copy.at(copy.centred_on(point.tile()));
        let pairs = entries.iter().zip((0..).map(PlanId));
        let ghosts: Vec<PlannedEntity> = pairs.map(|(entry, id)| entry.planned(id)).collect();
        let free = site.check(plan, &ghosts, &[]).is_ok();
        Some((ghosts, free))
    }

    /// A click with a copy in hand: all of it is placed or none, and it stays in hand.
    pub(super) fn place_copy_at(&mut self, edit: &mut Edit<'_>, point: Position) -> bool {
        let Tool::Paste(copy) = &self.tool else {
            return false;
        };
        let origin = copy.centred_on(point.tile());
        let result = edit.apply(|plan, site| plan.paste(site, copy, origin));
        self.report(result).is_some()
    }
}
