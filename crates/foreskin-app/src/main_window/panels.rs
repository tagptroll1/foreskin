//! The windows opened over the graph by what is done on it: choosers, node editors and
//! annotation properties.

use eframe::egui;

use super::MainWindow;
use crate::canvas::Canvas;
use crate::canvas::interact::ChooserRequest;

impl MainWindow {
    /// The "Add Item" (`item`) and "Add Recipe" buttons.
    pub(super) fn add_node(&mut self, ctx: &egui::Context, item: bool) {
        let request = self.document.as_ref().and_then(|d| self.canvas.add_request(d, item));
        if let Some(request) = request {
            self.canvas.release_link();
            self.open_chooser(ctx, request);
        }
    }

    fn open_chooser(&mut self, ctx: &egui::Context, request: ChooserRequest) {
        let Some(document) = &mut self.document else {
            return;
        };
        let settings = self.settings.get();
        let metrics = Canvas::metrics(settings);
        let ctrl = ctx.input(|i| i.modifiers.command);
        self.choosers
            .open(document.session_mut(), request, settings, metrics, ctrl);
        // Ctrl adds a passthrough node at once.
        document.refresh_dirty();
        ctx.request_repaint();
    }

    /// Opens what the canvas asked for and draws the open chooser.
    pub(super) fn show_choosers(&mut self, ctx: &egui::Context) {
        if let Some(request) = self.canvas.take_chooser_request() {
            self.open_chooser(ctx, request);
        }
        if let (Some(document), Some(viewer)) = (&mut self.document, self.canvas.area()) {
            let metrics = Canvas::metrics(self.settings.get());
            let textures = self.canvas.textures_mut();
            self.choosers
                .show(ctx, viewer, document, &mut self.settings, textures, metrics);
        }
        if !self.choosers.is_open() {
            self.canvas.release_link();
        }
    }

    /// Opens the editor of a clicked node and draws the open one.
    pub(super) fn show_editors(&mut self, ctx: &egui::Context) {
        let request = self.canvas.take_edit_request();
        let (Some(document), Some(viewer)) = (&mut self.document, self.canvas.area()) else {
            return;
        };
        if let Some(node) = request {
            self.editors.open(document.session_mut(), node);
            // Opening an editor may already write what its inputs show.
            document.refresh_dirty();
            ctx.request_repaint();
        }
        let metrics = Canvas::metrics(self.settings.get());
        let textures = self.canvas.textures_mut();
        self.editors.show(
            ctx,
            viewer,
            document,
            &self.settings,
            textures,
            metrics,
            &self.paths.user.templates,
        );
    }

    /// Opens the properties of the annotation asked for and draws the open window.
    pub(super) fn show_properties(&mut self, ctx: &egui::Context) {
        let request = self.canvas.take_properties_request();
        let Some(document) = &mut self.document else {
            return;
        };
        if let Some(request) = request {
            self.properties.open(document.annotations_mut(), request);
            document.refresh_dirty();
            ctx.request_repaint();
        }
        if let Some(added) = self.properties.show(ctx, document, &mut self.settings) {
            self.canvas.select_only(added.id);
        }
    }
}
