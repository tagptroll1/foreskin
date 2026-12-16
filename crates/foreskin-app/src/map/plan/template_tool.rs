//! The tool that places a segment template, repeated along its axis, as a block of machines.

use eframe::egui;
use foreskin_data::model::DataCache;
use foreskin_map::geometry::{Position, TilePosition};
use foreskin_map::plan::{Clipboard, NewEntity, Plan, PlanError, PlanId, PlannedEntity, RecipeIo, Site};
use foreskin_map::snapshot::MapSnapshot;
use foreskin_template::geometry::offset;
use foreskin_template::{Axis, Entry, Library, Repeat, StatsError, Template};

use super::{Edit, Planner, Tool};
use crate::map::graph_link::recipe_io;

/// The most copies one click places.
pub const MAX_COPIES: u32 = 100;

/// The name "Save as template" starts with.
pub const BLUEPRINT: &str = "Blueprint";

/// A template in hand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateTool {
    name: String,
    /// The entities of copy 0 with the top left of the template at (0, 0).
    parts: Vec<NewEntity>,
    /// Which of `parts` are crafters.
    crafters: Vec<usize>,
    /// Whether all crafters share one machine and recipe, so they can be one block.
    uniform: bool,
    io: RecipeIo,
    repeat: Option<Repeat>,
}

impl TemplateTool {
    pub fn new(template: &Template, io: RecipeIo) -> Self {
        let parts = template
            .entities
            .iter()
            .map(|entity| NewEntity {
                name: entity.name.clone(),
                size: entity.size,
                position: entity.position,
                direction: entity.direction,
                recipe: entity.recipe.clone(),
                settings: entity.settings.clone(),
            })
            .collect();
        let is_crafter = |entity: &PlannedEntity| {
            let facts = template.prototypes.get(&entity.name);
            facts.is_some_and(|facts| foreskin_map::plan::is_crafter(&facts.kind))
        };
        let crafters = (0..template.entities.len())
            .filter(|&at| is_crafter(&template.entities[at]))
            .collect();
        Self {
            name: template.name.clone(),
            parts,
            crafters,
            uniform: template.machine().is_some() && template.recipe().is_some(),
            io,
            repeat: template.repeat,
        }
    }

    /// Replaces the parts by `turned` of them; the crafters keep their index. Loose parts have
    /// no copy to turn, so an empty template stays as it is.
    fn remap(&mut self, turned: impl FnOnce(Clipboard) -> Clipboard) {
        if let Some(copy) = Clipboard::from_entries(&self.parts) {
            self.parts = turned(copy).at(TilePosition::new(0, 0));
        }
    }

    /// A quarter turn; the copies keep following the long side, so the axis swaps.
    pub fn turn(&mut self, back: bool) {
        self.remap(|copy| if back { copy.rotated_back() } else { copy.rotated() });
        if let Some(repeat) = &mut self.repeat {
            repeat.axis = match repeat.axis {
                Axis::Horizontal => Axis::Vertical,
                Axis::Vertical => Axis::Horizontal,
            };
        }
    }

    /// Mirrored left to right (`horizontal`) or top to bottom.
    pub fn flip(&mut self, horizontal: bool) {
        self.remap(|copy| {
            if horizontal {
                copy.flipped_horizontally()
            } else {
                copy.flipped_vertically()
            }
        });
    }

    /// How many copies `wanted` means for this template: one without a repeat.
    pub fn copies(&self, wanted: u32) -> u32 {
        match self.repeat {
            Some(_) => wanted.clamp(1, MAX_COPIES),
            None => 1,
        }
    }

    /// All copies with the top left of copy 0 at `at`; copy `k` is `k * period` along the axis.
    pub fn entries(&self, at: TilePosition, wanted: u32) -> Vec<NewEntity> {
        let copies = self.copies(wanted);
        let mut entries = Vec::with_capacity(self.parts.len() * copies as usize);
        for copy in 0..copies {
            // Same saturating step as the stats use; a plain cast would wrap a huge period.
            let (dx, dy) = self.repeat.map_or((0, 0), |repeat| offset(repeat, copy as i32));
            for part in &self.parts {
                let x = at.x.saturating_add(part.position.x).saturating_add(dx);
                let y = at.y.saturating_add(part.position.y).saturating_add(dy);
                entries.push(NewEntity {
                    position: TilePosition::new(x, y),
                    ..part.clone()
                });
            }
        }
        entries
    }

    /// The crafters among the ids of a placement made from [`TemplateTool::entries`].
    fn crafter_ids(&self, ids: &[PlanId]) -> Vec<PlanId> {
        let per_copy = self.parts.len().max(1);
        let found = ids.iter().enumerate();
        let is_crafter = |&(at, _): &(usize, &PlanId)| self.crafters.contains(&(at % per_copy));
        found.filter(is_crafter).map(|(_, &id)| id).collect()
    }

    /// Places everything or nothing; the crafters become a block if they are uniform. Returns the
    /// ids placed and the note about the block, if any.
    fn place(
        &self,
        plan: &mut Plan,
        site: Site<'_>,
        at: TilePosition,
        wanted: u32,
    ) -> Result<(Vec<PlanId>, Option<String>), PlanError> {
        let copies = self.copies(wanted);
        let ids = plan.place_all(site, &self.entries(at, wanted))?;
        if !self.uniform {
            let why = if self.crafters.is_empty() {
                "it has no machines"
            } else {
                "machines or recipes differ"
            };
            let note = format!("Placed {} x {copies}; {why}, so no block was made.", self.name);
            return Ok((ids, Some(note)));
        }
        let crafters = self.crafter_ids(&ids);
        plan.group(site.surface, &crafters, &self.name, &self.io)?;
        Ok((ids, None))
    }
}

/// The library as the build panel lists it, read when the section opens and after the template
/// editor was in use.
pub struct TemplateList {
    entries: Vec<Entry>,
    stale: bool,
    was_open: bool,
    copies: u32,
    /// The name field of "Save as template".
    pub(super) blueprint_name: String,
}

impl Default for TemplateList {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            stale: true,
            was_open: false,
            copies: 1,
            blueprint_name: BLUEPRINT.into(),
        }
    }
}

impl Planner {
    /// The template editor is in use: its saves show in the list when it next opens.
    pub fn templates_changed(&mut self) {
        self.templates.stale = true;
    }

    /// Takes up the tool that places `template` repeated; arming it again puts it down.
    pub fn arm_template(&mut self, template: &Template, data: Option<&DataCache>) {
        let io = template.recipe().and_then(|recipe| recipe_io(data?, recipe));
        self.tool = Tool::PlaceTemplate(Box::new(TemplateTool::new(template, io.unwrap_or_default())));
        self.selection.clear();
        self.drag = None;
        self.status = None;
        self.belts.forget();
    }

    /// What the template tool would put with its top left at the tile of `point`, and whether
    /// it may stand there.
    pub(super) fn template_ghost(
        &self,
        plan: &Plan,
        site: Site<'_>,
        point: Position,
    ) -> Option<(Vec<PlannedEntity>, bool)> {
        let Tool::PlaceTemplate(tool) = &self.tool else {
            return None;
        };
        let entries = tool.entries(point.tile(), self.templates.copies);
        let pairs = entries.iter().zip((0..).map(PlanId));
        let ghosts: Vec<PlannedEntity> = pairs.map(|(entry, id)| entry.planned(id)).collect();
        let free = site.check(plan, &ghosts, &[]).is_ok();
        Some((ghosts, free))
    }

    /// A click with the template tool: all copies are placed, or none.
    pub(super) fn place_template_at(&mut self, edit: &mut Edit<'_>, point: Position) -> bool {
        let Tool::PlaceTemplate(tool) = &self.tool else {
            return false;
        };
        let at = point.tile();
        let wanted = self.templates.copies;
        let result = edit.apply(|plan, site| tool.place(plan, site, at, wanted));
        let Some((_, note)) = self.report(result) else {
            return false;
        };
        // Stays in hand, like a copy: Q, Esc or a right click puts it down.
        self.status = note;
        true
    }
}

/// "Save as template" while a copy is in hand: a name field and a Save button.
pub(super) fn save_section(planner: &mut Planner, ui: &mut egui::Ui, library: &Library, snapshot: &MapSnapshot) {
    if !planner.holds_copy() {
        return;
    }
    ui.label("Save as template");
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut planner.templates.blueprint_name).desired_width(120.0));
        if ui.button("Save").clicked() {
            planner.save_copy_as_template(library, snapshot);
        }
    });
}

/// The "Templates" section above the build list. A click on a template arms it.
pub(super) fn section(planner: &mut Planner, ui: &mut egui::Ui, library: &Library, data: Option<&DataCache>) {
    let held = match &planner.tool {
        Tool::PlaceTemplate(tool) => Some(tool.name.clone()),
        _ => None,
    };
    let header = egui::CollapsingHeader::new("Templates");
    let shown = header.id_salt("map-build-templates").show(ui, |ui| {
        if planner.templates.stale || !planner.templates.was_open {
            planner.templates.entries = library.list().unwrap_or_else(|error| {
                log::warn!("The templates were not read: {error}");
                Vec::new()
            });
            planner.templates.stale = false;
        }
        let mut picked = None;
        if planner.templates.entries.is_empty() {
            ui.label("No templates yet.");
        }
        for entry in &planner.templates.entries {
            let template = &entry.template;
            let stats = template.stats();
            let armed = held.as_deref() == Some(template.name.as_str());
            let button = egui::Button::new(&template.name).selected(armed);
            let label = ui.add_enabled(stats.is_ok(), button);
            let label = match stats {
                Err(error @ StatsError::Overlap) => label.on_disabled_hover_text(error.to_string()),
                Ok(_) => label,
            };
            if label.clicked() {
                picked = Some(template.clone());
            }
        }
        let repeating = match &planner.tool {
            Tool::PlaceTemplate(tool) => tool.repeat.is_some(),
            _ => true,
        };
        ui.horizontal(|ui| {
            ui.label("Copies:");
            let mut copies = if repeating { planner.templates.copies } else { 1 };
            let field = egui::DragValue::new(&mut copies).range(1..=MAX_COPIES);
            ui.add_enabled(repeating, field)
                .on_disabled_hover_text("This template does not repeat");
            if repeating {
                planner.templates.copies = copies;
            }
        });
        picked
    });
    planner.templates.was_open = shown.body_returned.is_some();
    if let Some(Some(template)) = shown.body_returned {
        planner.arm_template(&template, data);
    }
}

#[cfg(test)]
mod tests;
