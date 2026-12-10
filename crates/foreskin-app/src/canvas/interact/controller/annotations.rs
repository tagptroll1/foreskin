//! What the controller does only for annotations: drawing a shape, dragging, the cursor and
//! the double click.

use std::collections::BTreeSet;

use eframe::egui::{CursorIcon, Modifiers, Pos2};
use foreskin_graph::annotations::{AnnotationId, AnnotationLayer, drawn_shape};
use foreskin_graph::graph::Bounds;
use foreskin_graph::nodes::{NodeId, Point};
use foreskin_graph::save::Annotation;

use super::{Controller, Drag, Target, box_highlight};
use crate::canvas::annotations::PropertiesRequest;
use crate::canvas::layout::node_at;

impl Controller {
    /// The outline of the shape being dragged out.
    pub fn draw_zone(&self) -> Option<Bounds> {
        (self.drag == Drag::DrawShape).then_some(self.selection_zone)
    }

    /// The annotations highlighted, like [`Controller::highlighted`].
    pub fn highlighted_annotations(&self, modifiers: Modifiers) -> BTreeSet<AnnotationId> {
        if self.drag == Drag::Selection {
            box_highlight(&self.annotations.selected, &self.annotations.boxed, modifiers)
        } else {
            self.annotations.selected.clone()
        }
    }

    /// The cursor over `point`; `None` for the usual one.
    pub fn cursor(&self, annotations: &AnnotationLayer, point: Point, scale: f32) -> Option<CursorIcon> {
        match self.drag {
            Drag::DrawShape => Some(CursorIcon::Crosshair),
            Drag::None if self.annotations.drawing => Some(CursorIcon::Crosshair),
            Drag::Item if self.pressed.is_none() => self.annotations.drag_cursor(),
            Drag::None if !self.view_dragging => self.annotations.cursor(annotations, point, scale),
            _ => None,
        }
    }

    /// A double click on an annotation asks for its properties.
    pub fn double_click(&mut self, target: &mut Target, screen: Pos2) {
        let point = target.view.screen_to_graph(screen);
        if node_at(&target.layouts(), point).is_none()
            && let Some(id) = self.annotations.pick(target.annotations, point, target.view.scale)
        {
            self.properties = Some(PropertiesRequest { id, new: false });
        }
    }

    /// Moves or resizes the pressed annotation; the selected nodes follow a move.
    pub(super) fn drag_annotation(&mut self, target: &mut Target, mouse: Point) {
        if let Some(offset) = self.annotations.drag(target.annotations, mouse) {
            let selected: Vec<NodeId> = self.selected.iter().copied().collect();
            target.session.move_nodes(&selected, offset);
        }
    }

    /// Lets go of the shape dragged out.
    pub(super) fn finish_shape(&mut self, target: &mut Target) {
        if std::mem::take(&mut self.annotations.drawing) {
            let shape = drawn_shape(&target.shapes, self.selection_zone, self.selection_origin);
            target.annotations.push(Annotation::Shape(shape));
        }
    }
}
