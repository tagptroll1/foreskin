//! Opening and running the "Export Image" window.

use eframe::egui;

use super::MainWindow;
use crate::export::{ExportWindow, View};
use crate::messages::Message;

impl MainWindow {
    /// `ExportImageButton_Click`.
    pub(super) fn open_export(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        let (offset, scale) = document.view();
        let view = self.canvas.area().map(|area| View {
            size: area.size(),
            scale,
            offset,
        });
        self.export = Some(ExportWindow::open(view, self.paths.user.exports.clone()));
    }

    /// Draws the open export window.
    pub(super) fn show_export(&mut self, ctx: &egui::Context) {
        let (Some(window), Some(document)) = (&mut self.export, &self.document) else {
            return;
        };
        let shown = window.show(ctx, document, self.settings.get(), self.paths.graphics());
        if shown.exporting {
            self.canvas.clear_selection();
        }
        if let Some(text) = shown.message {
            self.messages.push_back(Message::new(text));
            ctx.request_repaint();
        }
        if shown.closed {
            self.export = None;
        }
    }
}
