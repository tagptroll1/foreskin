//! Belts on the map: the belt tool (drag from tile to tile), the output end of an underground,
//! the inspector of a splitter, "Draw as belt" on a link and
//! following the line of the belt under the pointer.
//!
//! The rules and the belt graph are `foreskin_map::belts`; this reads egui and draws.

use std::hash::{DefaultHasher, Hash, Hasher};

use eframe::egui::{self, Color32, Pos2, Stroke, StrokeKind, vec2};
use foreskin_data::model::{DataCache, DataObject};
use foreskin_map::belts::{
    BeltGraph, End, PathTile, Piece, TileState, built_pieces, connected_ports, inward, path_between, planned_pieces,
    stepped, underground_output_tile,
};
use foreskin_map::geometry::{Position, TilePosition};
use foreskin_map::plan::{
    Footprint, LinkTarget, Plan, PlanDirection, PlanError, PlanId, PlannedEntity, PortKind, PortRef, Priority,
    Settings, Site, UndergroundKind,
};
use foreskin_map::snapshot::{MapSnapshot, Surface};
use foreskin_map::view::NameKind;

use super::{Drag, Edit, Planner, Tool, blocks};
use crate::map::entities::Frame;
use crate::map::hover::display_name;

/// The belt a new tool starts with.
const DEFAULT_BELT: &str = "transport-belt";
/// Filter choices shown at most.
const FILTER_ROWS: usize = 100;

const FOLLOW_FILL: Color32 = Color32::from_rgba_premultiplied(30, 80, 50, 70);
const FOLLOW_EDGE: Color32 = Color32::from_rgb(80, 200, 120);
const PATH_FREE: Color32 = Color32::from_rgba_premultiplied(40, 70, 110, 110);
const PATH_BLOCKED: Color32 = Color32::from_rgba_premultiplied(130, 40, 40, 130);

/// What the belt tools keep between frames.
#[derive(Default)]
pub(super) struct BeltState {
    /// The underground input whose output is yet to be placed.
    pub(super) pending: Option<PlanId>,
    /// The text of the filter chooser of the splitter inspector.
    pub(super) filter_search: String,
    /// The link whose menu is open, and where on the screen.
    pub(super) link_menu: Option<(usize, Pos2)>,
    /// Whether the menu was opened this frame: the click that did it does not close it.
    menu_fresh: bool,
    /// The belt the tool was last armed with.
    last_belt: Option<String>,
    /// The built belts of a surface, by its name and how many entities it had.
    built: Option<(String, usize, Vec<Piece>)>,
    /// The graph of built and planned belts and what the plan looked like for it.
    graph: Option<(u64, BeltGraph)>,
}

/// What a plan says of the belts of a surface; the graph is built again when it changes.
pub(super) fn fingerprint(plan: &Plan, surface: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    surface.hash(&mut hasher);
    for entity in plan.entities(surface) {
        entity.id.hash(&mut hasher);
        entity.name.hash(&mut hasher);
        entity.position.hash(&mut hasher);
        entity.direction.hash(&mut hasher);
        entity.settings.hash(&mut hasher);
    }
    if let Some(found) = plan.surfaces.get(surface) {
        for joined in &found.belt_ports {
            joined.port.hash(&mut hasher);
            joined.belt.hash(&mut hasher);
        }
    }
    hasher.finish()
}

impl BeltState {
    /// Forgets the pending output and an open menu.
    pub(super) fn forget(&mut self) {
        self.pending = None;
        self.link_menu = None;
    }

    /// Drops what was read off the map: another map can match in surface name and entity
    /// count and still have its belts turned, upgraded or prioritised differently.
    pub(super) fn map_changed(&mut self) {
        self.built = None;
        self.graph = None;
    }

    /// Whether built belts and a graph are kept.
    #[cfg(test)]
    pub(super) fn cached(&self) -> [bool; 2] {
        [self.built.is_some(), self.graph.is_some()]
    }

    /// The graph of the belts built on the surface and planned on it.
    pub(super) fn graph(&mut self, map: &MapSnapshot, surface: &Surface, plan: &Plan) -> &BeltGraph {
        let count = surface.entities.len();
        let current = matches!(&self.built, Some((name, len, _)) if *name == surface.name && *len == count);
        if !current {
            self.built = Some((surface.name.clone(), count, built_pieces(map, surface)));
            self.graph = None;
        }
        let key = fingerprint(plan, &surface.name);
        if self.graph.as_ref().is_some_and(|(have, _)| *have != key) {
            self.graph = None;
        }
        let built = &self.built;
        let (_, graph) = self.graph.get_or_insert_with(|| {
            let mut pieces = match built {
                Some((_, _, pieces)) => pieces.clone(),
                None => Vec::new(),
            };
            pieces.extend(planned_pieces(map, plan.entities(&surface.name)));
            let found = plan.surfaces.get(&surface.name);
            let ports = found.map(|found| found.belt_ports.clone()).unwrap_or_default();
            (key, BeltGraph::build(pieces, &ports))
        });
        graph
    }
}

/// The belts of a path, and the ports of its first and last belt.
type DrawnPath = (Vec<PathTile>, Option<PortRef>, Option<PortRef>);

/// The kind of a port.
fn port_kind(plan: &Plan, surface: &str, port: PortRef) -> Option<PortKind> {
    Some(plan.block(surface, port.block)?.port(port.port)?.kind)
}

/// The way into the block of a port on `tile`.
fn way_in(plan: &Plan, surface: &str, port: PortRef, tile: TilePosition) -> Option<PlanDirection> {
    let bounds = plan.block_bounds(surface, port.block)?;
    Some(inward(bounds, tile))
}

/// An end of a path on `tile`: on a port of the wanted kind it goes into or out of the block.
fn end_at(plan: &Plan, surface: &str, tile: TilePosition, wanted: PortKind) -> (End, Option<PortRef>) {
    let middle = Position::new(f64::from(tile.x) + 0.5, f64::from(tile.y) + 0.5);
    let found = blocks::port_at(plan, surface, middle);
    let port = found.filter(|&port| port_kind(plan, surface, port) == Some(wanted));
    let way = port.and_then(|port| way_in(plan, surface, port, tile));
    match (port, way) {
        (Some(port), Some(way)) => (End::port(tile, way), Some(port)),
        _ => (End::free(tile), None),
    }
}

impl Planner {
    /// Takes up the belt tool for a belt prototype, or puts it down if it is in hand.
    pub fn arm_belt(&mut self, name: &str) {
        let held = matches!(&self.tool, Tool::Belt { name: held, .. } if held == name);
        self.tool = if held {
            Tool::Select
        } else {
            Tool::Belt {
                name: name.to_string(),
                start: None,
            }
        };
        self.belts.last_belt = Some(name.to_string());
        self.belts.pending = None;
        self.selection.clear();
        self.drag = None;
        self.status = None;
    }

    /// "Draw as belt" of a link: the belt tool, drawing from the link's output port.
    pub(super) fn draw_link_as_belt(&mut self, plan: &Plan, index: usize) {
        let Some(link) = plan.links(&self.surface).get(index) else {
            return;
        };
        if !matches!(link.to, LinkTarget::Port(_)) {
            return;
        }
        let last = self.belts.last_belt.clone();
        let name = last.unwrap_or_else(|| DEFAULT_BELT.to_string());
        self.tool = Tool::Belt {
            name,
            start: Some(link.from),
        };
        self.belts.pending = None;
        self.selection.clear();
        self.drag = None;
        self.status = None;
    }

    /// The belts of a drag: the path, and the ports its ends are on.
    fn belt_path(&self, plan: &Plan, from: Position, to: Position) -> DrawnPath {
        let surface = self.surface.as_str();
        let armed = match &self.tool {
            Tool::Belt { start, .. } => *start,
            _ => None,
        };
        let start_tile = armed.and_then(|port| blocks::port_tile(plan, surface, port));
        let first = start_tile.unwrap_or_else(|| from.tile());
        let (start, start_port) = end_at(plan, surface, first, PortKind::Output);
        let (end, end_port) = end_at(plan, surface, to.tile(), PortKind::Input);
        (path_between(start, end), start_port, end_port)
    }

    /// A belt drag ends: the belts that can stand are planned, the others are counted.
    pub(super) fn finish_belt(&mut self, edit: &mut Edit<'_>, from: Position, to: Position) -> bool {
        let Tool::Belt { name, start } = &self.tool else {
            return false;
        };
        let (name, from_link) = (name.clone(), start.is_some());
        let (path, start, end) = self.belt_path(edit.plan, from, to);
        let result = edit.apply(|plan, site| plan.place_belt_path(site, &name, &path, start, end));
        let Some(drawn) = self.report(result) else {
            return false;
        };
        self.status = drawn.message();
        let replaced = self.replace_linked(edit);
        if replaced && from_link {
            self.tool = Tool::Select;
        }
        replaced || !drawn.placed.is_empty()
    }

    /// Abstract links whose ports a belt joins are replaced by it; whether there were any.
    fn replace_linked(&mut self, edit: &mut Edit<'_>) -> bool {
        let Some(map) = edit.site.map else {
            return false;
        };
        let surface = edit.site.surface;
        let found = edit.plan.surfaces.get(surface);
        let ports = found.map(|found| found.belt_ports.clone()).unwrap_or_default();
        let graph = BeltGraph::build(planned_pieces(map, edit.plan.entities(surface)), &ports);
        let pairs = connected_ports(&graph);
        if pairs.is_empty() {
            return false;
        }
        let result = edit.apply(|plan, site| Ok::<usize, PlanError>(plan.replace_links_by_belts(site.surface, &pairs)));
        self.report(result).is_some_and(|count| count > 0)
    }

    /// After placing: an underground input waits for its output.
    pub(super) fn wait_for_output(&mut self, plan: &Plan, id: PlanId) {
        let entity = plan.entity(&self.surface, id);
        let settings = entity.and_then(|entity| entity.settings.clone());
        let input = matches!(settings, Some(Settings::Underground { kind }) if kind == UndergroundKind::Input);
        if input {
            self.belts.pending = Some(id);
        }
    }

    /// A click while an underground input waits: its output goes in line with it.
    pub(super) fn finish_underground(&mut self, edit: &mut Edit<'_>, input: PlanId, point: Position) -> bool {
        let tile = point.tile();
        let result = edit.apply(|plan, site| plan.place_underground_output(site, input, tile));
        match result {
            Ok(_) => {
                self.belts.pending = None;
                self.status = None;
                true
            }
            Err(error) => {
                if error == PlanError::Unknown {
                    self.belts.pending = None;
                }
                self.status = Some(error.to_string());
                false
            }
        }
    }

    /// The ghost of the output end of the underground input that waits, and whether it may
    /// stand: out of reach it is shown at the furthest tile, not free.
    pub(super) fn output_ghost(&self, plan: &Plan, site: Site<'_>, point: Position) -> Option<(PlannedEntity, bool)> {
        let entity = plan.entity(site.surface, self.belts.pending?)?;
        let map = site.map?;
        let max = map
            .prototype(map.prototype_id(&entity.name)?)?
            .max_underground_distance?;
        let tile = underground_output_tile(entity.position, entity.direction, point.tile(), max);
        let (spot, in_reach) = match tile {
            Ok(spot) => (spot, true),
            Err(_) => {
                let reach = i32::try_from(max).unwrap_or(i32::MAX);
                (stepped(entity.position, entity.direction, reach), false)
            }
        };
        let kind = UndergroundKind::Output;
        let ghost = PlannedEntity {
            id: PlanId(0),
            position: spot,
            settings: Some(Settings::Underground { kind }),
            ..entity.clone()
        };
        let free = in_reach && site.check(plan, std::slice::from_ref(&ghost), &[]).is_ok();
        Some((ghost, free))
    }

    /// A right click on a link opens its menu.
    pub(super) fn open_link_menu(&mut self, plan: &Plan, point: Position, screen: Pos2) {
        if let Some(index) = blocks::link_index_at(plan, &self.surface, point) {
            self.belts.link_menu = Some((index, screen));
            self.belts.menu_fresh = true;
        }
    }
}

/// The link menu: "Draw as belt".
pub(super) fn show_link_menu(planner: &mut Planner, ctx: &egui::Context, plan: &Plan) {
    let Some((index, at)) = planner.belts.link_menu else {
        return;
    };
    let mut draw = false;
    let area = egui::Area::new(egui::Id::unique("map-link-menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .constrain(true)
        .show(ctx, |ui| {
            egui::Frame::menu(ui.style()).show(ui, |ui| {
                draw = ui.button("Draw as belt").clicked();
            });
        });
    let fresh = std::mem::take(&mut planner.belts.menu_fresh);
    let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    if draw {
        planner.belts.link_menu = None;
        planner.draw_link_as_belt(plan, index);
    } else if escape || (!fresh && area.response.clicked_elsewhere()) {
        planner.belts.link_menu = None;
    }
}

fn priority_name(priority: Priority) -> &'static str {
    match priority {
        Priority::None => "None",
        Priority::Left => "Left",
        Priority::Right => "Right",
    }
}

fn priority_combo(ui: &mut egui::Ui, salt: &str, label: &str, value: &mut Priority) -> bool {
    let before = *value;
    ui.horizontal(|ui| {
        ui.label(label);
        egui::ComboBox::from_id_salt(salt)
            .selected_text(priority_name(*value))
            .show_ui(ui, |ui| {
                for option in [Priority::None, Priority::Left, Priority::Right] {
                    ui.selectable_value(value, option, priority_name(option));
                }
            });
    });
    *value != before
}

/// The item chooser of the filter: "None" or one of the preset's items, narrowed by a search.
fn filter_combo(ui: &mut egui::Ui, text: &mut String, data: Option<&DataCache>, chosen: &mut Option<String>) -> bool {
    let shown = |name: &str| {
        let known = data.and_then(|data| display_name(data, NameKind::Item, name));
        known.unwrap_or_else(|| name.to_string())
    };
    let current = chosen.as_deref().map_or_else(|| "None".to_string(), shown);
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label("Filter");
        egui::ComboBox::from_id_salt("splitter-filter")
            .selected_text(current)
            .show_ui(ui, |ui| {
                ui.add(egui::TextEdit::singleline(text).hint_text("Search"));
                if ui.selectable_label(chosen.is_none(), "None").clicked() {
                    *chosen = None;
                    changed = true;
                }
                let Some(data) = data else {
                    return;
                };
                let needle = text.to_lowercase();
                let mut rows: Vec<(String, String)> = Vec::new();
                for (name, &id) in data.items().iter() {
                    let friendly = data[id].friendly_name().to_string();
                    if friendly.to_lowercase().contains(&needle) || name.contains(&needle) {
                        rows.push((friendly, name.to_string()));
                    }
                }
                rows.sort();
                for (friendly, name) in rows.into_iter().take(FILTER_ROWS) {
                    let selected = chosen.as_deref() == Some(name.as_str());
                    if ui.selectable_label(selected, friendly).clicked() {
                        *chosen = Some(name);
                        changed = true;
                    }
                }
            });
    });
    changed
}

/// Whether a planned entity has settings the inspector shows.
pub(super) fn has_settings(plan: &Plan, surface: &str, id: PlanId) -> bool {
    plan.entity(surface, id).is_some_and(|entity| entity.settings.is_some())
}

/// What the panel shows of a selected underground belt or splitter; whether the plan changed.
pub(super) fn inspector(
    planner: &mut Planner,
    ui: &mut egui::Ui,
    edit: &mut Edit<'_>,
    data: Option<&DataCache>,
    id: PlanId,
) -> bool {
    let entity = edit.plan.entity(edit.site.surface, id);
    let settings = entity.and_then(|entity| entity.settings.clone());
    match settings {
        Some(Settings::Underground { kind }) => {
            let text = match kind {
                UndergroundKind::Input => "Underground entrance",
                UndergroundKind::Output => "Underground exit",
            };
            ui.label(text);
            false
        }
        Some(Settings::Splitter {
            input_priority,
            output_priority,
            filter,
        }) => {
            ui.label("Left and right as the splitter faces");
            let (mut input, mut output, mut chosen) = (input_priority, output_priority, filter);
            let mut changed = priority_combo(ui, "splitter-input", "Input priority", &mut input);
            changed |= priority_combo(ui, "splitter-output", "Output priority", &mut output);
            changed |= filter_combo(ui, &mut planner.belts.filter_search, data, &mut chosen);
            if !changed {
                return false;
            }
            let new = Settings::Splitter {
                input_priority: input,
                output_priority: output,
                filter: chosen,
            };
            let result = edit.apply(|plan, site| plan.set_settings(site.surface, id, Some(new)));
            planner.report(result).is_some()
        }
        // An inserter has its own inspector.
        Some(Settings::Inserter { .. }) | None => false,
    }
}

fn tile_rect(frame: Frame<'_>, footprint: Footprint) -> egui::Rect {
    frame.camera.screen_rect(frame.area, footprint.world())
}

/// An arrow over a tile, pointing the way a belt carries.
fn arrow(frame: Frame<'_>, rect: egui::Rect, direction: PlanDirection, color: Color32) {
    let (dx, dy) = direction.delta();
    let along = vec2(dx as f32, dy as f32) * rect.width() * 0.6;
    let painter = frame.painter;
    painter.arrow(rect.center() - along * 0.5, along, Stroke::new(1.5, color));
}

/// The belt drag's preview and the line of the belt under the pointer.
pub(super) fn paint(planner: &mut Planner, frame: Frame<'_>, plan: &Plan, site: Site<'_>, pointer: Option<Position>) {
    if let Some(Drag::Belt { from, to }) = planner.drag
        && let Tool::Belt { name, .. } = &planner.tool
    {
        let (path, _, _) = planner.belt_path(plan, from, to);
        for step in &path {
            let state = plan.belt_tile_state(site, name, step);
            let color = if state == TileState::Blocked {
                PATH_BLOCKED
            } else {
                PATH_FREE
            };
            let rect = tile_rect(frame, Footprint::new(step.tile, (1, 1), PlanDirection::North));
            frame.painter.rect_filled(rect, 0.0, color);
            arrow(frame, rect, step.direction, Color32::WHITE);
        }
        return;
    }
    let following = matches!(planner.tool, Tool::Select | Tool::Belt { .. }) && planner.drag.is_none();
    let (Some(point), true, Some((map, _, surface))) = (pointer, following, site.charted()) else {
        return;
    };
    let graph = planner.belts.graph(map, surface, plan);
    let Some(hovered) = graph.node_at(point.tile()) else {
        return;
    };
    for (index, id) in graph.line(hovered).into_iter().enumerate() {
        let Some(node) = graph.node(id) else {
            continue;
        };
        let rect = tile_rect(frame, node.piece.footprint);
        frame.painter.rect_filled(rect, 0.0, FOLLOW_FILL);
        let stroke = Stroke::new(1.5, FOLLOW_EDGE);
        frame.painter.rect_stroke(rect, 0.0, stroke, StrokeKind::Inside);
        if index % 2 == 0 {
            arrow(frame, rect, node.piece.direction, FOLLOW_EDGE);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use foreskin_map::geometry::{BoundingBox, Direction};
    use foreskin_map::snapshot::{Entity, EntityDetails, EntityPrototype, PrototypeId};

    use super::*;

    /// One built belt on the tile 0,0, facing `direction`.
    fn map(direction: Direction) -> MapSnapshot {
        let prototype = EntityPrototype {
            name: DEFAULT_BELT.into(),
            kind: DEFAULT_BELT.into(),
            tile_width: 1,
            tile_height: 1,
            collision_box: BoundingBox::default(),
            map_color: None,
            belt_speed: Some(0.03125),
            inserter: None,
            max_underground_distance: None,
            beacon: None,
            pole: None,
            electric: false,
        };
        let belt = Entity {
            prototype: PrototypeId(0),
            position: Position::new(0.5, 0.5),
            direction,
            details: EntityDetails::Plain,
        };
        let surface = Surface {
            game_index: 1,
            name: "nauvis".into(),
            label: "Nauvis".into(),
            zone: None,
            chunks: Vec::new(),
            entities: vec![belt],
        };
        MapSnapshot::new(BTreeMap::new(), vec![surface], vec![prototype], Vec::new())
    }

    fn facing(planner: &mut Planner, map: &MapSnapshot) -> PlanDirection {
        let graph = planner.belts.graph(map, &map.surfaces[0], &Plan::default());
        let node = graph.node_at(TilePosition::new(0, 0)).unwrap();
        graph.node(node).unwrap().piece.direction
    }

    #[test]
    fn a_new_map_with_the_same_count_is_read_again() {
        let mut planner = Planner::default();
        assert_eq!(facing(&mut planner, &map(Direction(4))), PlanDirection::East);
        planner.map_changed();
        assert_eq!(facing(&mut planner, &map(Direction(8))), PlanDirection::South);
    }
}
