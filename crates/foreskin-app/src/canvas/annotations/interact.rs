//! Selecting, moving and resizing annotations with the mouse
//! (`ProductionGraphViewer.Annotations` and `AnnotationElement`), apart from egui's events.

use std::collections::BTreeSet;

use eframe::egui::{CursorIcon, Modifiers};
use foreskin_graph::annotations::{AnnotationId, AnnotationLayer, Handle, Resize};
use foreskin_graph::graph::Bounds;
use foreskin_graph::nodes::Point;
use foreskin_graph::save::Annotation;

/// The annotation under the left button.
#[derive(Debug, Clone)]
struct Press {
    id: AnnotationId,
    mouse: Point,
    start: Annotation,
    /// It was selected already, so a drag moves or resizes it; otherwise it draws a
    /// selection box.
    claimed: bool,
    handle: Option<Handle>,
}

#[derive(Debug, Default)]
pub struct AnnotationState {
    pub selected: BTreeSet<AnnotationId>,
    /// Under the selection box.
    pub boxed: BTreeSet<AnnotationId>,
    /// "Add Shape" was chosen: the next left drag draws one.
    pub drawing: bool,
    pressed: Option<Press>,
}

fn resize_cursor(handle: Handle) -> CursorIcon {
    match handle {
        Handle::TopLeft | Handle::BottomRight => CursorIcon::ResizeNwSe,
        Handle::TopRight | Handle::BottomLeft => CursorIcon::ResizeNeSw,
        Handle::TopCenter | Handle::BottomCenter => CursorIcon::ResizeVertical,
        Handle::MiddleLeft | Handle::MiddleRight => CursorIcon::ResizeHorizontal,
    }
}

impl AnnotationState {
    /// Forgets annotations that are gone.
    pub fn prune(&mut self, layer: &AnnotationLayer) {
        self.selected.retain(|&id| layer.contains(id));
        self.boxed.retain(|&id| layer.contains(id));
        if self.pressed.as_ref().is_some_and(|p| !layer.contains(p.id)) {
            self.pressed = None;
        }
    }

    /// The frontmost annotation a click at `point` hits.
    pub fn pick(&self, layer: &AnnotationLayer, point: Point, scale: f32) -> Option<AnnotationId> {
        layer
            .iter()
            .rev()
            .find(|(id, annotation)| annotation.pick(point, self.selected.contains(id), scale))
            .map(|(id, _)| id)
    }

    pub fn press(&mut self, layer: &AnnotationLayer, id: AnnotationId, mouse: Point, scale: f32) {
        let claimed = self.selected.contains(&id);
        self.pressed = layer.get(id).map(|annotation| Press {
            id,
            mouse,
            start: annotation.clone(),
            claimed,
            handle: claimed.then(|| annotation.handle_at(mouse, scale)).flatten(),
        });
    }

    pub fn release(&mut self) {
        self.pressed = None;
    }

    /// Whether a drag of the pressed annotation acts on it.
    pub fn claimed(&self) -> bool {
        self.pressed.as_ref().is_some_and(|p| p.claimed)
    }

    /// The pointer dragged to `mouse`. Returns how far the selection moved, which the nodes
    /// have to follow; resizing moves nothing else.
    pub fn drag(&mut self, layer: &mut AnnotationLayer, mouse: Point) -> Option<Point> {
        let press = self.pressed.as_ref().filter(|p| p.claimed)?;
        let id = press.id;
        let (dx, dy) = (mouse.x.wrapping_sub(press.mouse.x), mouse.y.wrapping_sub(press.mouse.y));
        let annotation = layer.get_mut(id)?;
        if let Some(handle) = press.handle {
            let resize = Resize {
                start: &press.start,
                handle,
            };
            *annotation = resize.apply(dx, dy);
            return None;
        }
        let (x, y) = press.start.center();
        let (old_x, old_y) = annotation.center();
        let delta = Point::new(
            x.wrapping_add(dx).wrapping_sub(old_x),
            y.wrapping_add(dy).wrapping_sub(old_y),
        );
        if delta == Point::default() {
            return None;
        }
        annotation.translate(delta.x, delta.y);
        for &other in self.selected.iter().filter(|&&other| other != id) {
            if let Some(annotation) = layer.get_mut(other) {
                annotation.translate(delta.x, delta.y);
            }
        }
        Some(delta)
    }

    pub fn move_selected(&self, layer: &mut AnnotationLayer, offset: Point) {
        for &id in &self.selected {
            if let Some(annotation) = layer.get_mut(id) {
                annotation.translate(offset.x, offset.y);
            }
        }
    }

    /// The selection box is now `zone`.
    pub fn box_update(&mut self, layer: &AnnotationLayer, zone: Bounds) {
        self.boxed = layer
            .iter()
            .filter(|(_, annotation)| annotation.lasso_intersects_edge(zone))
            .map(|(id, _)| id)
            .collect();
    }

    /// The pressed annotation was let go without a drag. `true` if it is now the only thing
    /// selected, so the nodes have to be deselected.
    pub fn click(&mut self, modifiers: Modifiers, view_dragged: bool) -> bool {
        let Some(press) = &self.pressed else {
            return false;
        };
        let id = press.id;
        if press.claimed && modifiers.alt {
            self.selected.remove(&id);
        } else if press.claimed && modifiers.command {
            if !self.selected.remove(&id) {
                self.selected.insert(id);
            }
        } else if !view_dragged {
            if modifiers.command {
                self.selected.insert(id);
            } else if !modifiers.alt {
                self.selected = BTreeSet::from([id]);
                return true;
            }
        }
        false
    }

    pub fn remove(&mut self, layer: &mut AnnotationLayer, id: AnnotationId) {
        layer.remove(id);
        self.prune(layer);
    }

    pub fn remove_selected(&mut self, layer: &mut AnnotationLayer) {
        for id in std::mem::take(&mut self.selected) {
            layer.remove(id);
        }
        self.prune(layer);
    }

    /// The cursor over `point` while nothing is dragged.
    pub fn cursor(&self, layer: &AnnotationLayer, point: Point, scale: f32) -> Option<CursorIcon> {
        layer.iter().rev().find_map(|(id, annotation)| {
            let selected = self.selected.contains(&id);
            if selected && let Some(handle) = annotation.handle_at(point, scale) {
                return Some(resize_cursor(handle));
            }
            annotation.grabs(point, selected, scale).then_some(CursorIcon::Move)
        })
    }

    /// The cursor while the pressed annotation is dragged.
    pub fn drag_cursor(&self) -> Option<CursorIcon> {
        let press = self.pressed.as_ref().filter(|p| p.claimed)?;
        Some(press.handle.map_or(CursorIcon::Move, resize_cursor))
    }
}
