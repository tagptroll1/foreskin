//! The context menu, what its entries leave to the canvas, and the delete question.

use eframe::egui;
use foreskin_graph::annotations::new_text;
use foreskin_graph::nodes::Point;
use foreskin_graph::save::Annotation;

use super::annotations::{self, PropertiesRequest};
use super::interact::menu::Effect;
use super::interact::menu_view;
use super::{Canvas, DELETE_WITHOUT_ASKING, DeleteQuestion};
use crate::document::Document;
use crate::settings::store::Settings;

impl Canvas {
    pub(super) fn show_menu(&mut self, ctx: &egui::Context, document: &mut Document, settings: &Settings) {
        let Some(menu) = &self.menu else {
            return;
        };
        match menu_view::show(ctx, menu, &mut self.controller.paste_options) {
            menu_view::Response::Open => {}
            menu_view::Response::Closed => self.menu = None,
            menu_view::Response::Chosen(action) => {
                let (session, layer) = document.parts_mut();
                let effect = self.controller.choose(session, layer, menu, action);
                self.menu = None;
                match effect {
                    Effect::Copy(text) => ctx.copy_text(text),
                    Effect::DeleteSelected => self.delete(document, DeleteQuestion::Nodes),
                    Effect::DeleteSelection => self.delete(document, DeleteQuestion::Selection),
                    Effect::AddText(at) => self.add_text(ctx, document, settings, at),
                    Effect::None | Effect::Choose(_) | Effect::PlaceOnMap(_) | Effect::Summarize(_) => {}
                }
                document.refresh_dirty();
                ctx.request_repaint();
            }
        }
    }

    /// "Add Text": the label is added, then its properties are asked for.
    fn add_text(&mut self, ctx: &egui::Context, document: &mut Document, settings: &Settings, at: Point) {
        let defaults = annotations::text_defaults(settings);
        let text = new_text(&defaults, at, |text| annotations::measure(ctx, text));
        let id = document.annotations_mut().push(Annotation::Text(text));
        self.controller.annotations.selected.insert(id);
        self.controller.properties = Some(PropertiesRequest { id, new: true });
    }

    /// How many things the delete in question would take.
    fn delete_count(&self, what: DeleteQuestion) -> usize {
        let nodes = self.controller.selected.len();
        match what {
            DeleteQuestion::Nodes => nodes,
            DeleteQuestion::Selection => nodes + self.controller.annotations.selected.len(),
        }
    }

    /// Deletes the selection, asking first if it is large.
    pub(super) fn delete(&mut self, document: &mut Document, what: DeleteQuestion) {
        if self.delete_count(what) > DELETE_WITHOUT_ASKING {
            self.confirm_delete = Some(what);
        } else {
            self.delete_now(document, what);
        }
    }

    fn delete_now(&mut self, document: &mut Document, what: DeleteQuestion) {
        let (session, layer) = document.parts_mut();
        match what {
            DeleteQuestion::Nodes => self.controller.delete_selected(session),
            DeleteQuestion::Selection => self.controller.delete_selection(session, layer),
        }
    }

    pub(super) fn delete_question(&mut self, ctx: &egui::Context, document: &mut Document) {
        let Some(what) = self.confirm_delete else {
            return;
        };
        let count = self.delete_count(what);
        let question = match what {
            DeleteQuestion::Nodes => format!("You are deleting {count} nodes. \nAre you sure?"),
            DeleteQuestion::Selection => format!("You are deleting {count} items.\nAre you sure?"),
        };
        let response = egui::Modal::new(egui::Id::unique("confirm-delete")).show(ctx, |ui| {
            ui.strong("Confirm delete.");
            ui.label(question);
            ui.horizontal(|ui| {
                let yes = ui.button("Yes").clicked();
                let no = ui.button("No").clicked();
                (yes || no).then_some(yes)
            })
            .inner
        });
        let closed = response.should_close().then_some(false);
        if let Some(delete) = response.inner.or(closed) {
            self.confirm_delete = None;
            if delete {
                self.delete_now(document, what);
                document.refresh_dirty();
            }
        }
    }
}
