//! The window of the node menu's "Summarize node / selection".

use eframe::egui;

use super::MainWindow;
use crate::summary::SelectionWindow;

impl MainWindow {
    /// Opens the window for what the menu asked, and draws it while it is open.
    pub(super) fn show_selection_summary(&mut self, ctx: &egui::Context) {
        if let Some(ids) = self.canvas.take_summarize_request()
            && let Some(document) = &self.document
        {
            let session = document.session();
            let round = self.settings.get().round_assembler_count;
            self.selection_summary = Some(SelectionWindow::open(session.graph(), session.data(), &ids, round));
        }
        let (Some(window), Some(document)) = (&mut self.selection_summary, &self.document) else {
            return;
        };
        let textures = self.canvas.textures_mut();
        if window.show(ctx, document.session().data(), textures) {
            self.selection_summary = None;
        }
    }
}
