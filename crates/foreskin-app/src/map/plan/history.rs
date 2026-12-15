//! Undo and redo as snapshots of the whole value. `seen` is the value as of the last change
//! the history knows of, so the value is only cloned when it changes, never per frame.

use foreskin_map::plan::Plan;

use super::Planner;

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

/// Steps kept; the oldest is dropped past this.
pub const MAX_STEPS: usize = 100;

#[derive(Debug, Clone)]
pub struct History<T> {
    undo: Vec<T>,
    redo: Vec<T>,
    seen: Option<T>,
    /// Inside `begin_group`..`end_group`: whether the step of the group is pushed yet.
    group: Option<bool>,
}

impl<T> Default for History<T> {
    fn default() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            seen: None,
            group: None,
        }
    }
}

impl<T: Clone + PartialEq> History<T> {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    // Not used by the builder yet (toolbar buttons and multi-frame edits come later); tested.
    #[allow(dead_code)]
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    #[allow(dead_code)]
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Start of a frame: a value that is not what the history left it as was changed from
    /// outside, so the steps no longer fit it.
    pub fn sync(&mut self, now: &T) {
        match &self.seen {
            Some(seen) if seen == now => {}
            Some(_) => {
                self.clear();
                self.seen = Some(now.clone());
            }
            None => self.seen = Some(now.clone()),
        }
    }

    /// `now` is the result of an edit. Frames between `begin_group` and `end_group` make one step.
    pub fn commit(&mut self, now: &T) {
        let Some(before) = self.seen.replace(now.clone()) else {
            return;
        };
        match &mut self.group {
            Some(true) => return,
            Some(pushed) => *pushed = true,
            None => {}
        }
        self.redo.clear();
        self.undo.push(before);
        if self.undo.len() > MAX_STEPS {
            self.undo.remove(0);
        }
    }

    /// Edits from here to `end_group` are one step.
    pub fn begin_group(&mut self) {
        if self.group.is_none() {
            self.group = Some(false);
        }
    }

    pub fn end_group(&mut self) {
        self.group = None;
    }

    /// Puts back the value before the last step; whether there was one.
    pub fn undo(&mut self, now: &mut T) -> bool {
        self.group = None;
        let Some(before) = self.undo.pop() else {
            return false;
        };
        self.redo.push(std::mem::replace(now, before));
        self.seen = Some(now.clone());
        true
    }

    /// Re-applies the last undone step; whether there was one.
    pub fn redo(&mut self, now: &mut T) -> bool {
        self.group = None;
        let Some(after) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(now, after));
        self.seen = Some(now.clone());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A value with the history already synced to it.
    fn start() -> (History<i32>, i32) {
        let mut history = History::default();
        history.sync(&0);
        (history, 0)
    }

    fn edit(history: &mut History<i32>, value: &mut i32, to: i32) {
        history.sync(value);
        *value = to;
        history.commit(value);
    }

    #[test]
    fn undo_and_redo_walk_the_steps() {
        let (mut history, mut value) = start();
        edit(&mut history, &mut value, 1);
        edit(&mut history, &mut value, 2);
        assert!(history.undo(&mut value));
        assert_eq!(value, 1);
        assert!(history.undo(&mut value));
        assert_eq!(value, 0);
        assert!(!history.undo(&mut value));
        assert!(history.redo(&mut value));
        assert!(history.redo(&mut value));
        assert_eq!(value, 2);
        assert!(!history.redo(&mut value));
        assert_eq!(value, 2);
    }

    #[test]
    fn a_new_edit_drops_the_redo_steps() {
        let (mut history, mut value) = start();
        edit(&mut history, &mut value, 1);
        history.undo(&mut value);
        assert!(history.can_redo());
        edit(&mut history, &mut value, 5);
        assert!(!history.can_redo());
        assert!(!history.redo(&mut value));
        history.undo(&mut value);
        assert_eq!(value, 0);
    }

    #[test]
    fn keeps_at_most_a_hundred_steps() {
        let (mut history, mut value) = start();
        for to in 1..=150 {
            edit(&mut history, &mut value, to);
        }
        let mut undone = 0;
        while history.undo(&mut value) {
            undone += 1;
        }
        assert_eq!(undone, MAX_STEPS);
        assert_eq!(value, 50);
    }

    #[test]
    fn a_group_of_frames_is_one_step() {
        let (mut history, mut value) = start();
        edit(&mut history, &mut value, 1);
        history.begin_group();
        edit(&mut history, &mut value, 2);
        edit(&mut history, &mut value, 3);
        edit(&mut history, &mut value, 4);
        history.end_group();
        edit(&mut history, &mut value, 5);
        history.undo(&mut value);
        assert_eq!(value, 4);
        history.undo(&mut value);
        assert_eq!(value, 1);
        history.undo(&mut value);
        assert_eq!(value, 0);
        assert!(!history.can_undo());
    }

    #[test]
    fn an_empty_group_adds_no_step() {
        let (mut history, mut value) = start();
        history.begin_group();
        history.end_group();
        assert!(!history.undo(&mut value));
    }

    #[test]
    fn a_change_from_outside_clears_the_steps() {
        let (mut history, mut value) = start();
        edit(&mut history, &mut value, 1);
        history.undo(&mut value);
        value = 9;
        history.sync(&value);
        assert!(!history.can_undo());
        assert!(!history.can_redo());
        assert!(!history.undo(&mut value));
        assert_eq!(value, 9);
        edit(&mut history, &mut value, 10);
        history.undo(&mut value);
        assert_eq!(value, 9);
    }
}
