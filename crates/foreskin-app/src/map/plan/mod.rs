//! Planning on the map: the tool in hand, the selection and what pointer and keys do with
//! them. The rules and commands are `foreskin_map::plan`; `input` reads egui, `panel` is the
//! "Build" side panel and `paint` draws.

mod belt;
mod blocks;
mod decon;
mod flow_labels;
mod history;
mod input;
mod inserters;
mod paint;
mod paint_blocks;
mod panel;
mod paste_tool;
mod remove;
mod template_tool;
#[cfg(test)]
mod tests;

use std::path::Path;

use foreskin_map::geometry::{Position, TilePosition};
use foreskin_map::plan::{
    Clipboard, NewEntity, Plan, PlanDirection, PlanError, PlanId, PlannedEntity, PortRef, SaveRef, Site,
};
use foreskin_map::view::WorldRect;

use self::belt::BeltState;
use self::blocks::BlockTool;
pub use self::blocks::GraphInfo;
use self::flow_labels::FlowLabels;
pub use self::input::{View, handle};
pub use self::paint::{paint, paint_copy, paint_status, tooltip};
pub use self::panel::{PANEL_WIDTH, RecipeRequest, show as show_panel};
use self::template_tool::{TemplateList, TemplateTool};

use super::icons::{EntityIcons, RecipeIcons};

/// What loading a save means for the document's plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveChange {
    None,
    /// Nothing is planned, or on no save yet: the plan is of this save now.
    Bind,
    /// The plan was made on the named save: ask whether to keep it.
    Ask(String),
}

pub fn save_change(plan: &Plan, save: &Path) -> SaveChange {
    match &plan.save_ref {
        Some(made_on) if !plan.is_empty() && made_on.path != save => SaveChange::Ask(made_on.name.clone()),
        Some(_) if !plan.is_empty() => SaveChange::None,
        _ => SaveChange::Bind,
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Select,
    Place {
        name: String,
        direction: PlanDirection,
    },
    /// The machines of a graph node, placed as a block.
    PlaceBlock(Box<BlockTool>),
    /// A segment template, repeated along its axis.
    PlaceTemplate(Box<TemplateTool>),
    /// A copy in hand (Ctrl+C, Ctrl+X, Ctrl+V), placed whole with each click.
    Paste(Box<Clipboard>),
    /// The deconstruction planner (Alt+D): a dragged box removes what it reaches.
    Decon,
    /// Belts drawn by dragging; `start` is the output port a belt is drawn from.
    Belt {
        name: String,
        start: Option<PortRef>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Drag {
    /// The selection rectangle.
    Select { from: Position, to: Position },
    /// The box of the deconstruction planner.
    Decon { from: Position, to: Position },
    /// The selection, taken at `from`.
    Move { from: Position, to: Position },
    /// A link from a port to wherever it is dropped.
    Link { from: PortRef, to: Position },
    /// A port moved along the outline of its block.
    Port { port: PortRef, to: Position },
    /// A belt path from one tile to another.
    Belt { from: Position, to: Position },
}

/// The plan being edited and the surface it is shown on.
pub struct Edit<'a> {
    pub plan: &'a mut Plan,
    pub site: Site<'a>,
    /// The save of the shown map.
    pub save: Option<&'a Path>,
}

impl Edit<'_> {
    /// Runs a command; the first thing planned ties the plan to the shown save.
    fn apply<R>(&mut self, command: impl FnOnce(&mut Plan, Site<'_>) -> Result<R, PlanError>) -> Result<R, PlanError> {
        let was_empty = self.plan.is_empty();
        let done = command(self.plan, self.site)?;
        if was_empty && self.save.is_some() {
            self.plan.save_ref = self.save.map(SaveRef::of);
        }
        Ok(done)
    }
}

/// The name and direction of the built entity under `at`, if its type can be planned.
fn built_under(site: Site<'_>, at: Position) -> Option<(String, PlanDirection)> {
    let (map, _, surface) = site.charted()?;
    let id = foreskin_map::view::entity_at(map, surface, at)?;
    let entity = surface.entity(id)?;
    let prototype = map.prototype(entity.prototype)?;
    if !foreskin_map::plan::is_plannable(&prototype.kind) {
        return None;
    }
    // Sixteen steps round; the nearest quarter.
    let direction = match (entity.direction.0.wrapping_add(2) / 4) % 4 {
        1 => PlanDirection::East,
        2 => PlanDirection::South,
        3 => PlanDirection::West,
        _ => PlanDirection::North,
    };
    Some((prototype.name.clone(), direction))
}

fn whole_tiles(from: Position, to: Position) -> TilePosition {
    TilePosition::new((to.x - from.x).round() as i32, (to.y - from.y).round() as i32)
}

fn spanned(a: Position, b: Position) -> WorldRect {
    let min = Position::new(a.x.min(b.x), a.y.min(b.y));
    WorldRect::new(min, Position::new(a.x.max(b.x), a.y.max(b.y)))
}

/// The tool and selection on the shown surface. The methods that return a `bool` say whether
/// the plan changed.
#[derive(Default)]
pub struct Planner {
    tool: Tool,
    selection: Vec<PlanId>,
    /// The surface the selection is on.
    surface: String,
    drag: Option<Drag>,
    /// Where the pointer was last frame during a right drag that removes.
    removing: Option<Position>,
    /// Why the last command was refused.
    status: Option<String>,
    /// The text of the build list's filter.
    search: String,
    icons: EntityIcons,
    recipe_icons: RecipeIcons,
    /// What the graph says of the blocks, from the app.
    info: GraphInfo,
    /// What the belt tools keep.
    belts: BeltState,
    /// The throughput numbers on the belts.
    flow: FlowLabels,
    /// Blocks, links and ports are not offered (the template editor).
    no_blocks: bool,
    /// The templates of the build panel.
    templates: TemplateList,
    /// Ctrl+Z and Ctrl+Y steps of the plan.
    history: history::History<Plan>,
}

impl Planner {
    /// The selected entities of the shown surface.
    pub fn selection(&self) -> &[PlanId] {
        &self.selection
    }

    /// A planner without the block tools: no grouping, links or ports.
    pub fn without_blocks() -> Self {
        Self {
            no_blocks: true,
            ..Self::default()
        }
    }

    /// The "Show throughput" toggle of the toolbar.
    pub fn show_throughput(&mut self) -> &mut bool {
        &mut self.flow.shown
    }

    /// Forgets the selection and tool of another document.
    pub fn reset(&mut self) {
        self.tool = Tool::Select;
        self.selection.clear();
        self.drag = None;
        self.remove_end();
        self.status = None;
        self.belts.forget();
        self.history.clear();
    }

    /// Forgets what was worked out from the built belts of the map shown until now. The
    /// tool, selection and history are of the plan and stay.
    pub fn map_changed(&mut self) {
        self.belts.map_changed();
        self.flow.map_changed();
    }

    /// Whether built belts, a belt graph and flow labels are kept.
    #[cfg(test)]
    pub(super) fn cached(&self) -> [bool; 3] {
        let [built, graph] = self.belts.cached();
        [built, graph, self.flow.cached()]
    }

    pub fn set_surface(&mut self, surface: &str) {
        if self.surface != surface {
            self.surface = surface.to_string();
            self.selection.clear();
            self.drag = None;
            self.remove_end();
            self.status = None;
            self.belts.forget();
        }
    }

    /// Takes up the place tool for `name`, or puts it down if it already holds that.
    pub fn arm(&mut self, name: &str) {
        let held = matches!(&self.tool, Tool::Place { name: held, .. } if held == name);
        self.tool = if held {
            Tool::Select
        } else {
            Tool::Place {
                name: name.to_string(),
                direction: PlanDirection::North,
            }
        };
        self.selection.clear();
        self.drag = None;
        self.status = None;
        self.belts.pending = None;
    }

    fn report<R>(&mut self, result: Result<R, PlanError>) -> Option<R> {
        match result {
            Ok(done) => {
                self.status = None;
                Some(done)
            }
            Err(error) => {
                self.status = Some(error.to_string());
                None
            }
        }
    }

    fn toggle(&mut self, id: PlanId) {
        match self.selection.iter().position(|&selected| selected == id) {
            Some(at) => {
                self.selection.remove(at);
            }
            None => self.selection.push(id),
        }
    }

    /// A left click; `extend` (Ctrl or Shift) adds to or takes from the selection.
    pub fn click(&mut self, edit: &mut Edit<'_>, point: Position, extend: bool) -> bool {
        if matches!(self.tool, Tool::Place { .. })
            && let Some(input) = self.belts.pending
        {
            return self.finish_underground(edit, input, point);
        }
        match &self.tool {
            Tool::Place { name, direction } => {
                let Some(entry) = NewEntity::at(edit.site, name, point, *direction) else {
                    return false;
                };
                let result = edit.apply(|plan, site| plan.place(site, entry));
                let placed = self.report(result);
                if let Some(id) = placed {
                    self.wait_for_output(edit.plan, id);
                }
                placed.is_some()
            }
            Tool::PlaceBlock(_) => self.place_block_at(edit, point),
            Tool::PlaceTemplate(_) => self.place_template_at(edit, point),
            Tool::Paste(_) => self.place_copy_at(edit, point),
            Tool::Decon => self.decon_box(edit, point, point),
            Tool::Belt { .. } => self.finish_belt(edit, point, point),
            Tool::Select => {
                self.status = None;
                match edit.plan.entity_at(edit.site.surface, point) {
                    Some(id) if extend => self.toggle(id),
                    Some(id) => self.selection = vec![id],
                    None if !extend => self.selection.clear(),
                    None => {}
                }
                false
            }
        }
    }

    /// A left drag begins: on a planned entity it moves the selection, on empty ground it
    /// draws the selection rectangle.
    pub fn press(&mut self, plan: &Plan, point: Position, shift: bool) {
        if matches!(self.tool, Tool::Belt { .. }) {
            self.status = None;
            self.drag = Some(Drag::Belt { from: point, to: point });
            return;
        }
        if self.holds_decon() {
            self.decon_press(point);
            return;
        }
        if self.tool != Tool::Select {
            return;
        }
        self.status = None;
        if let Some(port) = blocks::port_at(plan, &self.surface, point) {
            self.press_port(port, shift, point);
            return;
        }
        self.drag = Some(match plan.entity_at(&self.surface, point) {
            Some(id) => {
                if !self.selection.contains(&id) {
                    self.selection = vec![id];
                }
                Drag::Move { from: point, to: point }
            }
            None => Drag::Select { from: point, to: point },
        });
    }

    pub fn drag_to(&mut self, point: Position) {
        if let Some(
            Drag::Select { to, .. }
            | Drag::Decon { to, .. }
            | Drag::Move { to, .. }
            | Drag::Link { to, .. }
            | Drag::Port { to, .. }
            | Drag::Belt { to, .. },
        ) = &mut self.drag
        {
            *to = point;
        }
    }

    /// The drag ends at `point`; with the place tool that is a click.
    pub fn release(&mut self, edit: &mut Edit<'_>, point: Position, extend: bool) -> bool {
        if matches!(self.tool, Tool::Belt { .. }) {
            let from = match self.drag.take() {
                Some(Drag::Belt { from, .. }) => from,
                _ => point,
            };
            return self.finish_belt(edit, from, point);
        }
        if self.holds_decon() {
            return self.decon_release(edit, point);
        }
        if self.tool != Tool::Select {
            return self.click(edit, point, extend);
        }
        self.drag_to(point);
        match self.drag.take() {
            Some(Drag::Move { from, to }) => {
                let delta = whole_tiles(from, to);
                if delta == TilePosition::default() {
                    return false;
                }
                let result = edit.apply(|plan, site| plan.move_by(site, &self.selection, delta));
                self.report(result).is_some()
            }
            Some(Drag::Select { from, to }) => {
                let found = edit.plan.entities_in(edit.site.surface, spanned(from, to));
                if !extend {
                    self.selection.clear();
                }
                for id in found {
                    if !self.selection.contains(&id) {
                        self.selection.push(id);
                    }
                }
                false
            }
            Some(Drag::Link { from, to }) => self.finish_link(edit, from, to),
            Some(Drag::Port { port, to }) => self.finish_port_move(edit, port, to),
            Some(Drag::Belt { .. } | Drag::Decon { .. }) | None => false,
        }
    }

    /// Turns the entity in hand, else the selection.
    pub fn rotate(&mut self, edit: &mut Edit<'_>) -> bool {
        if self.turn_copy(false) {
            return false;
        }
        if let Tool::Place { direction, .. } = &mut self.tool {
            *direction = direction.turned();
            return false;
        }
        if self.selection.is_empty() {
            return false;
        }
        let result = edit.apply(|plan, site| plan.rotate(site, &self.selection));
        self.report(result).is_some()
    }

    /// Shift+R: like [`Planner::rotate`], a quarter turn counter-clockwise.
    pub fn rotate_back(&mut self, edit: &mut Edit<'_>) -> bool {
        if self.turn_copy(true) {
            return false;
        }
        if let Tool::Place { direction, .. } = &mut self.tool {
            *direction = direction.turned_back();
            return false;
        }
        if self.selection.is_empty() {
            return false;
        }
        let result = edit.apply(|plan, site| plan.rotate_back(site, &self.selection));
        self.report(result).is_some()
    }

    /// Q: puts the tool down and clears the selection, with any drag or pending underground
    /// output, all at once. Else picks the entity under `at` (see [`Planner::pipette`]).
    pub fn clear_or_pipette(&mut self, plan: &Plan, site: Site<'_>, at: Option<Position>) {
        if self.tool != Tool::Select || !self.selection.is_empty() {
            self.tool = Tool::Select;
            self.selection.clear();
            self.drag = None;
            self.status = None;
            self.belts.forget();
        } else if let Some(at) = at {
            self.pipette(plan, site, at);
        }
    }

    /// Takes the planned entity under `at` into hand, else the built one if it can be planned;
    /// its direction is kept. Belts arm the belt tool. Nothing there: nothing happens.
    pub fn pipette(&mut self, plan: &Plan, site: Site<'_>, at: Position) {
        let planned = plan
            .entity_at(site.surface, at)
            .and_then(|id| plan.entity(site.surface, id))
            .map(|found| (found.name.clone(), found.direction));
        let picked = planned.or_else(|| built_under(site, at));
        let Some((name, direction)) = picked else {
            return;
        };
        // Without a loaded map the type is unknown: the names of the belts then stand for it.
        let is_belt = match site.kind(&name) {
            Some(kind) => kind == "transport-belt",
            None => name.ends_with("transport-belt"),
        };
        if is_belt {
            self.arm_belt(&name);
        } else {
            self.tool = Tool::Place { name, direction };
        }
        self.selection.clear();
        self.drag = None;
        self.status = None;
        self.belts.forget();
    }

    pub fn delete(&mut self, edit: &mut Edit<'_>) -> bool {
        if self.selection.is_empty() {
            return false;
        }
        let result = edit.apply(|plan, site| plan.delete(site.surface, &self.selection));
        self.selection.clear();
        self.drag = None;
        self.report(result).is_some()
    }

    /// Esc or a right click: puts the tool down, else drops the drag, else the selection.
    pub fn escape(&mut self) {
        self.status = None;
        self.belts.forget();
        if self.tool != Tool::Select {
            self.tool = Tool::Select;
            if matches!(self.drag, Some(Drag::Decon { .. })) {
                self.drag = None;
            }
        } else if self.drag.is_some() {
            self.drag = None;
        } else {
            self.selection.clear();
        }
    }

    /// What the place tool would put at `point`, and whether it may stand there.
    fn ghost(&self, plan: &Plan, site: Site<'_>, point: Position) -> Option<(PlannedEntity, bool)> {
        let Tool::Place { name, direction } = &self.tool else {
            return None;
        };
        if self.belts.pending.is_some() {
            return self.output_ghost(plan, site, point);
        }
        let ghost = NewEntity::at(site, name, point, *direction)?.planned(PlanId(0));
        let free = site.check(plan, std::slice::from_ref(&ghost), &[]).is_ok();
        Some((ghost, free))
    }

    /// The selection where the drag would put it, and whether it may go there.
    fn moving(&self, plan: &Plan, site: Site<'_>) -> Option<(Vec<PlannedEntity>, bool)> {
        let Some(Drag::Move { from, to }) = self.drag else {
            return None;
        };
        let moved = plan.moved(site.surface, &self.selection, whole_tiles(from, to));
        let free = site.check(plan, &moved, &self.selection).is_ok();
        Some((moved, free))
    }
}
