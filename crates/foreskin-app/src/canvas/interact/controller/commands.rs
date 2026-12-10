//! The keyboard commands of the canvas: clipboard, moving and deleting the selection.

use eframe::egui::Key;
use foreskin_graph::annotations::AnnotationLayer;
use foreskin_graph::nodes::{NodeId, Point};
use foreskin_graph::session::Session;

use super::{Controller, Drag, Target, move_unit};

impl Controller {
    /// Ctrl+C and Ctrl+X: the clipboard text of the selection. `None` during a drag.
    pub fn copy(&mut self, session: &mut Session, annotations: &mut AnnotationLayer, cut: bool) -> Option<String> {
        if self.busy() {
            return None;
        }
        let selected: Vec<NodeId> = self.selected.iter().copied().collect();
        let chosen = annotations.selected(&self.annotations.selected);
        if cut {
            self.selected.clear();
            self.annotations.remove_selected(annotations);
            Some(session.cut(&selected, &chosen))
        } else {
            Some(session.copy(&selected, &chosen))
        }
    }

    /// Ctrl+V: pastes centred on the pointer and selects what is new. `false` if nothing was
    /// pasted.
    pub fn paste(&mut self, target: &mut Target, text: &str) -> bool {
        if self.busy() {
            return false;
        }
        let origin = target.view.screen_to_graph(self.pointer);
        match target.session.paste(text, origin, target.grid) {
            Ok(pasted) => {
                self.selected = pasted.nodes.into_iter().collect();
                self.annotations.selected = pasted
                    .annotations
                    .into_iter()
                    .map(|annotation| target.annotations.push(annotation))
                    .collect();
                true
            }
            Err(error) => {
                log::warn!("Non-Foreskin paste or invalid clipboard JSON: {error}");
                false
            }
        }
    }

    /// Arrow keys move the selection, WASD the view, Escape stops "Add Shape". `false` if
    /// nothing that is saved can have changed.
    pub fn key(&mut self, target: &mut Target, key: Key, shift: bool) -> bool {
        if key == Key::Escape && self.annotations.drawing {
            self.annotations.drawing = false;
            if self.drag == Drag::DrawShape {
                self.drag = Drag::None;
            }
            return false;
        }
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
        self.annotations.move_selected(target.annotations, offset);
        true
    }

    /// Whether Delete acts now.
    pub fn can_delete(&self) -> bool {
        let nothing = self.selected.is_empty() && self.annotations.selected.is_empty();
        self.drag == Drag::None && self.link.is_none() && !nothing
    }

    /// Deletes the selected nodes.
    pub fn delete_selected(&mut self, session: &mut Session) {
        let selected: Vec<NodeId> = std::mem::take(&mut self.selected).into_iter().collect();
        session.delete_nodes(&selected);
    }

    /// Deletes the selected nodes and annotations.
    pub fn delete_selection(&mut self, session: &mut Session, annotations: &mut AnnotationLayer) {
        self.annotations.remove_selected(annotations);
        self.delete_selected(session);
    }
}
