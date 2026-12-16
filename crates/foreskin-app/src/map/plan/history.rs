//! The builder's side of undo and redo; the snapshot history itself is `crate::history`.

use foreskin_map::plan::Plan;

use super::Planner;

pub(super) use crate::history::History;

impl Planner {
    /// Start of a frame's input: a plan changed outside the builder is not an undo step.
    pub(super) fn history_sync(&mut self, plan: &Plan) {
        self.history.sync(plan);
    }

    /// The plan was edited by the builder.
    pub(super) fn history_commit(&mut self, plan: &Plan) {
        self.history.commit(plan);
    }

    /// Edits until `history_end_group` are one undo step.
    pub(super) fn history_begin_group(&mut self) {
        self.history.begin_group();
    }

    pub(super) fn history_end_group(&mut self) {
        self.history.end_group();
    }

    /// Ctrl+Z; whether the plan changed.
    pub(super) fn undo(&mut self, plan: &mut Plan) -> bool {
        let done = self.history.undo(plan);
        self.after_history(done)
    }

    /// Ctrl+Y and Ctrl+Shift+Z; whether the plan changed.
    pub(super) fn redo(&mut self, plan: &mut Plan) -> bool {
        let done = self.history.redo(plan);
        self.after_history(done)
    }

    /// Ids may be gone after a step: nothing stays selected, the tool stays.
    fn after_history(&mut self, done: bool) -> bool {
        if done {
            self.selection.clear();
            self.drag = None;
            self.belts.pending = None;
        }
        done
    }
}
