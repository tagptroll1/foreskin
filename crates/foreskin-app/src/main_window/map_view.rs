//! The map beside the graph: which of the two fills the window, and what a map load reports.

use eframe::egui;

use super::{Action, MainWindow};
use crate::map::{MapEvent, MapView};
use crate::messages::Message;

/// The map view and whether it is shown instead of the graph.
#[derive(Default)]
pub(super) struct MapPane {
    pub(super) view: MapView,
    pub(super) shown: bool,
}

/// Whether an action works on the graph, so that the graph has to be shown for it.
fn works_on_graph(action: Action) -> bool {
    matches!(
        action,
        Action::New
            | Action::Load
            | Action::Import
            | Action::AddItem
            | Action::AddRecipe
            | Action::Autoconnect
            | Action::AlignSelected
    )
}

impl MapPane {
    /// Switches the view for [`Action::ToggleMap`] and for actions on the graph.
    pub(super) fn follow(&mut self, action: Action) {
        if action == Action::ToggleMap {
            self.shown = !self.shown;
        } else if works_on_graph(action) {
            self.shown = false;
        }
    }
}

impl MainWindow {
    /// The graph or the map, whichever is chosen. The hidden one keeps its state.
    pub(super) fn show_central(&mut self, ui: &mut egui::Ui) {
        // The graph takes no input under an open chooser or editor (`SubwindowOpen`).
        let enabled = !self.blocked() && !self.choosers.is_open() && !self.editors.is_open();
        let mut map_action = None;
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
            if self.map.shown {
                let data = self.document.as_ref().map(|document| document.session().data());
                map_action = self.map.view.show(ui, data);
            } else if let Some(document) = &mut self.document {
                self.canvas.show(ui, document, self.settings.get(), enabled);
            }
        });
        // Out of the panel: choosing a save blocks.
        if let Some(action) = map_action {
            let last_save = &self.settings.get().last_map_save;
            self.map.view.perform(ui.ctx(), action, &self.paths, last_save);
        }
    }

    pub(super) fn poll_map(&mut self) {
        match self.map.view.poll() {
            Some(MapEvent::Loaded(save)) => {
                let save = save.to_string_lossy().into_owned();
                self.settings.update(|s| s.last_map_save = save);
            }
            Some(MapEvent::Failed(text)) => {
                log::error!("Failed to load the map: {text}");
                self.messages.push_back(Message::new(text));
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_toggle_and_graph_actions_choose_the_view() {
        let mut pane = MapPane::default();
        assert!(!pane.shown);
        pane.follow(Action::ToggleMap);
        assert!(pane.shown);
        pane.follow(Action::Save);
        assert!(pane.shown);
        pane.follow(Action::AddItem);
        assert!(!pane.shown);
        pane.follow(Action::ToggleMap);
        pane.follow(Action::ToggleMap);
        assert!(!pane.shown);
    }
}
