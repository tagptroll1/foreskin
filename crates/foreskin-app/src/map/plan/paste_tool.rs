//! The copy in hand, like a Factorio blueprint: Ctrl+C, Ctrl+X and Ctrl+V put it there, it
//! follows the pointer as a ghost with its centre on the pointer tile, R and F/G turn and flip
//! it, and each click places all of it.

use foreskin_map::geometry::{Position, TilePosition};
use foreskin_map::plan::{Clipboard, Plan, PlanId, PlannedEntity, Site};
use foreskin_map::snapshot::MapSnapshot;
use foreskin_template::Library;

use super::template_tool::BLUEPRINT;
use super::{Edit, Planner, Tool};
use crate::template::session::build_template;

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

    /// Whether a copy or a template is in hand: the tools R, F and G act on.
    pub(super) fn holds_blueprint(&self) -> bool {
        matches!(self.tool, Tool::Paste(_) | Tool::PlaceTemplate(_))
    }

    /// R and Shift+R with a copy or template in hand: whether it was turned.
    pub(super) fn turn_copy(&mut self, back: bool) -> bool {
        match &mut self.tool {
            Tool::Paste(copy) => **copy = if back { copy.rotated_back() } else { copy.rotated() },
            Tool::PlaceTemplate(tool) => tool.turn(back),
            _ => return false,
        }
        true
    }

    /// F (`horizontal`) and G with a copy or template in hand: whether it was flipped.
    pub(super) fn flip_copy(&mut self, horizontal: bool) -> bool {
        match &mut self.tool {
            Tool::Paste(copy) => {
                **copy = if horizontal {
                    copy.flipped_horizontally()
                } else {
                    copy.flipped_vertically()
                };
            }
            Tool::PlaceTemplate(tool) => tool.flip(horizontal),
            _ => return false,
        }
        true
    }

    /// "Save as template": the copy in hand as it is (turned, flipped) goes to the library as a
    /// template that does not repeat. Returns the file stem; errors go to the status line. The
    /// copy stays in hand.
    pub(super) fn save_copy_as_template(&mut self, library: &Library, snapshot: &MapSnapshot) -> Option<String> {
        let Tool::Paste(copy) = &self.tool else {
            return None;
        };
        let entities: Vec<PlannedEntity> = copy
            .at(TilePosition::new(0, 0))
            .iter()
            .zip((1..).map(PlanId))
            .map(|(entry, id)| entry.planned(id))
            .collect();
        let name = self.templates.blueprint_name.trim().to_string();
        let name = if name.is_empty() { BLUEPRINT.to_string() } else { name };
        let mut template = build_template(snapshot, &name, entities, None);
        template.normalize();
        match library.save(&template) {
            Ok(stem) => {
                self.templates_changed();
                self.status = Some(format!("Saved template {name}."));
                Some(stem)
            }
            Err(error) => {
                self.status = Some(format!("The template was not saved: {error}"));
                None
            }
        }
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
