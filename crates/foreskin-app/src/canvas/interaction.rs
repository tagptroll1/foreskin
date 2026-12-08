//! Mouse and keyboard handling of the canvas (`ProductionGraphViewer`'s event handlers and the
//! dragging of `BaseNodeElement`), apart from egui.

use std::collections::BTreeSet;

use eframe::egui::{Key, Modifiers, PointerButton, Pos2};
use foreskin_graph::graph::Bounds;
use foreskin_graph::nodes::{NodeId, Point};
use foreskin_graph::session::{Grid, Session};

use super::layout::{NodeLayout, node_at, node_views, rect};
use super::style::Detail;
use super::transform::Viewport;

/// A press becomes a drag once the squared distance in pixels exceeds this.
const MIN_DRAG_DIFF: f32 = 30.0;

/// What the events act on.
pub struct Target<'a> {
    pub session: &'a mut Session,
    pub view: &'a mut Viewport,
    pub grid: Grid,
    /// The major grid unit, 0 for none.
    pub major: i32,
    pub round_assemblers: bool,
    pub detail: Detail,
}

impl Target<'_> {
    fn layouts(&self) -> Vec<NodeLayout> {
        node_views(self.session, self.round_assemblers, self.detail)
            .iter()
            .map(NodeLayout::new)
            .collect()
    }

    fn location(&self, id: NodeId) -> Option<Point> {
        self.session.graph().node(id).map(|node| node.location)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Drag {
    #[default]
    None,
    /// The pressed node.
    Item,
    Selection,
}

/// The node under the left button.
#[derive(Debug, Clone, Copy)]
struct Pressed {
    node: NodeId,
    mouse: Point,
    start: Point,
    /// Dragging a tab makes a link, not a move.
    on_tab: bool,
}

#[derive(Debug, Clone, Copy, Default)]
struct Buttons {
    left: bool,
    middle: bool,
    right: bool,
}

impl Buttons {
    fn set(&mut self, button: PointerButton, down: bool) {
        match button {
            PointerButton::Primary => self.left = down,
            PointerButton::Middle => self.middle = down,
            PointerButton::Secondary => self.right = down,
            _ => {}
        }
    }
}

/// The nodes highlighted while a box is dragged: Alt takes its nodes away, Ctrl adds them,
/// without either only they are.
pub fn box_highlight(selected: &BTreeSet<NodeId>, boxed: &BTreeSet<NodeId>, modifiers: Modifiers) -> BTreeSet<NodeId> {
    if modifiers.alt {
        selected - boxed
    } else if modifiers.command {
        selected | boxed
    } else {
        boxed.clone()
    }
}

/// The selection once the box is let go.
pub fn box_commit(selected: &mut BTreeSet<NodeId>, boxed: &BTreeSet<NodeId>, modifiers: Modifiers) {
    if modifiers.alt {
        selected.retain(|id| !boxed.contains(id));
    } else {
        if !modifiers.command {
            selected.clear();
        }
        selected.extend(boxed);
    }
}

/// The box between two corners.
pub fn zone(a: Point, b: Point) -> Bounds {
    rect(a.x.min(b.x), a.y.min(b.y), (a.x - b.x).abs(), (a.y - b.y).abs())
}

/// With Shift, a drag keeps to the axis through `origin` it is furthest along.
pub fn lock_to_axis(location: Point, mouse: Point, origin: Point) -> Point {
    if (mouse.x - origin.x).abs() > (mouse.y - origin.y).abs() {
        Point::new(location.x, origin.y)
    } else {
        Point::new(origin.x, location.y)
    }
}

/// How far an arrow key moves the selection.
pub fn move_unit(minor: i32, major: i32, shift: bool) -> i32 {
    let unit = if minor > 0 { minor } else { 6 };
    match shift {
        false => unit,
        true if major > minor => major,
        true => unit * 4,
    }
}

#[derive(Debug, Default)]
pub struct Controller {
    pub selected: BTreeSet<NodeId>,
    boxed: BTreeSet<NodeId>,
    drag: Drag,
    buttons: Buttons,
    press_screen: Pos2,
    /// The pointer, as last reported.
    pointer: Pos2,
    pressed: Option<Pressed>,
    view_dragging: bool,
    view_origin: Point,
    selection_origin: Point,
    selection_zone: Bounds,
    lock_axis: bool,
    drag_origin: Point,
}

impl Controller {
    /// The selection box being dragged.
    pub fn selection_zone(&self) -> Option<Bounds> {
        (self.drag == Drag::Selection).then_some(self.selection_zone)
    }

    /// Where the locked axes cross, while a node is dragged with Shift.
    pub fn locked_axis(&self, grid: Grid) -> Option<Point> {
        (self.lock_axis && self.drag == Drag::Item).then(|| grid.align_point(self.drag_origin))
    }

    pub fn highlighted(&self, modifiers: Modifiers) -> BTreeSet<NodeId> {
        if self.drag == Drag::Selection {
            box_highlight(&self.selected, &self.boxed, modifiers)
        } else {
            self.selected.clone()
        }
    }

    /// Whether a drag is changing the graph or the view.
    pub fn busy(&self) -> bool {
        self.drag != Drag::None || self.view_dragging
    }

    /// Forgets nodes that are gone.
    pub fn prune(&mut self, session: &Session) {
        let exists = |id: &NodeId| session.graph().node(*id).is_some();
        self.selected.retain(exists);
        self.boxed.retain(exists);
        if self.pressed.is_some_and(|p| !exists(&p.node)) {
            self.pressed = None;
        }
    }

    pub fn mouse_down(&mut self, target: &mut Target, screen: Pos2, button: PointerButton, modifiers: Modifiers) {
        self.buttons.set(button, true);
        self.press_screen = screen;
        self.pointer = screen;
        let point = target.view.screen_to_graph(screen);
        let layouts = target.layouts();
        let clicked = node_at(&layouts, point);
        match button {
            PointerButton::Middle | PointerButton::Secondary => self.view_origin = point,
            PointerButton::Primary => {
                self.pressed = clicked.and_then(|node| {
                    Some(Pressed {
                        node: node.id,
                        mouse: point,
                        start: target.location(node.id)?,
                        on_tab: node.on_tab(point),
                    })
                });
                self.selection_origin = point;
                self.selection_zone = Bounds::default();
                let keep =
                    modifiers.command || modifiers.alt || clicked.is_some_and(|node| self.selected.contains(&node.id));
                if !keep {
                    self.selected.clear();
                }
            }
            _ => {}
        }
    }

    pub fn mouse_move(&mut self, target: &mut Target, screen: Pos2) {
        self.pointer = screen;
        let point = target.view.screen_to_graph(screen);
        match self.drag {
            Drag::None => {
                if (screen - self.press_screen).length_sq() > MIN_DRAG_DIFF {
                    if self.buttons.middle || self.buttons.right {
                        self.view_dragging = true;
                    }
                    if self.pressed.is_some() {
                        self.drag = Drag::Item;
                    } else if self.buttons.left {
                        self.drag = Drag::Selection;
                    }
                }
            }
            Drag::Item => {
                self.drag_node(target, point);
                self.view_dragging |= self.buttons.middle;
            }
            Drag::Selection => {
                self.selection_zone = zone(self.selection_origin, point);
                self.boxed = target
                    .layouts()
                    .iter()
                    .filter(|node| node.intersects(self.selection_zone))
                    .map(|node| node.id)
                    .collect();
                self.view_dragging |= self.buttons.middle;
            }
        }
        if self.view_dragging {
            target.view.pan(
                point.x.wrapping_sub(self.view_origin.x),
                point.y.wrapping_sub(self.view_origin.y),
            );
            // The view is only held to the graph while no node is being dragged along.
            if self.pressed.is_none() {
                target.view.limit(target.session.graph().bounds());
            }
        }
    }

    /// Moves the pressed node to follow `mouse`, and the rest of the selection with it.
    fn drag_node(&mut self, target: &mut Target, mouse: Point) {
        let Some(pressed) = self.pressed.filter(|p| !p.on_tab) else {
            return;
        };
        let Some(old) = target.location(pressed.node) else {
            return;
        };
        let mut location = target.grid.align_point(Point::new(
            pressed.start.x + mouse.x - pressed.mouse.x,
            pressed.start.y + mouse.y - pressed.mouse.y,
        ));
        if self.lock_axis {
            location = lock_to_axis(location, mouse, self.drag_origin);
        }
        if location == old {
            return;
        }
        target.session.set_location(pressed.node, location);
        if self.selected.contains(&pressed.node) {
            let others: Vec<NodeId> = self.selected.iter().copied().filter(|&id| id != pressed.node).collect();
            target
                .session
                .move_nodes(&others, Point::new(location.x - old.x, location.y - old.y));
        }
    }

    /// Whether Shift is held; changing it during a drag moves the node at once.
    pub fn set_axis_lock(&mut self, target: &mut Target, lock: bool) {
        if self.lock_axis == lock {
            return;
        }
        self.lock_axis = lock;
        let location = self.pressed.and_then(|p| target.location(p.node));
        self.drag_origin = target.grid.align_point(location.unwrap_or_default());
        if self.drag == Drag::Item {
            let mouse = target.view.screen_to_graph(self.pointer);
            self.drag_node(target, mouse);
        }
    }

    pub fn mouse_up(&mut self, button: PointerButton, modifiers: Modifiers) {
        self.buttons.set(button, false);
        match button {
            PointerButton::Secondary | PointerButton::Middle => self.view_dragging = false,
            PointerButton::Primary => {
                if self.drag == Drag::Selection {
                    box_commit(&mut self.selected, &self.boxed, modifiers);
                    self.boxed.clear();
                } else if self.drag == Drag::None
                    && let Some(pressed) = self.pressed
                {
                    // A plain click opens the node's editor, which is not ported yet.
                    if modifiers.alt {
                        self.selected.remove(&pressed.node);
                    } else if modifiers.command && !self.selected.remove(&pressed.node) {
                        self.selected.insert(pressed.node);
                    }
                }
                self.drag = Drag::None;
                self.pressed = None;
            }
            _ => {}
        }
    }

    /// Arrow keys move the selection, WASD the view. `false` for other keys.
    pub fn key(&mut self, target: &mut Target, key: Key, shift: bool) -> bool {
        let unit = move_unit(target.grid.unit, target.major, shift);
        let pan = (10.0 / target.view.scale) as i32 * if shift { 5 } else { 1 };
        let offset = match key {
            Key::ArrowLeft => Point::new(-unit, 0),
            Key::ArrowRight => Point::new(unit, 0),
            Key::ArrowUp => Point::new(0, -unit),
            Key::ArrowDown => Point::new(0, unit),
            Key::W | Key::A | Key::S | Key::D => {
                match key {
                    Key::W => target.view.pan(0, pan),
                    Key::A => target.view.pan(pan, 0),
                    Key::S => target.view.pan(0, -pan),
                    _ => target.view.pan(-pan, 0),
                }
                target.view.limit(target.session.graph().bounds());
                return true;
            }
            _ => return false,
        };
        let selected: Vec<NodeId> = self.selected.iter().copied().collect();
        target.session.move_nodes(&selected, offset);
        true
    }

    /// Whether Delete acts now.
    pub fn can_delete(&self) -> bool {
        self.drag == Drag::None && !self.selected.is_empty()
    }

    pub fn delete_selected(&mut self, session: &mut Session) {
        let selected: Vec<NodeId> = std::mem::take(&mut self.selected).into_iter().collect();
        session.delete_nodes(&selected);
    }
}

#[cfg(test)]
mod tests;
