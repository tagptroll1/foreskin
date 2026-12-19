//! Mouse and keyboard handling of the canvas, apart from egui (except `menu_view`):
//! `controller` takes the events, `drag` is the link being dragged, `menu` the context menus.

mod carrier_menu;
pub mod controller;
pub mod drag;
pub mod menu;
pub mod menu_view;

use eframe::egui::Pos2;
use foreskin_data::model::FRange;
use foreskin_graph::nodes::{NodeDirection, Point};
use foreskin_graph::quality::ItemQualityPair;
use foreskin_graph::session::Connect;

/// How long the clipboard text asked for may take to arrive, in seconds.
const PASTE_TIMEOUT: f64 = 1.0;

/// The clipboard text asked for by a right click: it arrives as a paste event, which must not
/// be taken for Ctrl+V. None arrives for an empty clipboard, so the wait ends after a while.
#[derive(Debug, Default)]
pub struct PasteRequest {
    until: Option<f64>,
}

impl PasteRequest {
    pub fn ask(&mut self, now: f64) {
        self.until = Some(now + PASTE_TIMEOUT);
    }

    /// Whether a paste event at `now` is the one asked for.
    pub fn claim(&mut self, now: f64) -> bool {
        self.until.take().is_some_and(|until| now <= until)
    }
}

/// The hook for the item and recipe choosers (`ItemChooserPanel`, `RecipeChooserPanel`): the
/// canvas asks, and [`Canvas::take_chooser_request`](super::Canvas::take_chooser_request) hands
/// the question to whoever answers it with `Session::add_node`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChooserRequest {
    /// "Add Item": pick an item, then ask for a recipe for it.
    Item {
        /// Where to open, in screen coordinates.
        screen: Pos2,
        /// Where the node goes, in graph coordinates (not yet snapped).
        location: Point,
    },
    /// "Add Recipe", or a link let go over empty space.
    Recipe {
        screen: Pos2,
        location: Point,
        /// The dragged item; `None` for "Add Recipe".
        item: Option<ItemQualityPair>,
        /// The temperatures of the dragged fluid around the origin.
        temperature: FRange,
        connect: Connect,
        /// The direction of the new node.
        direction: NodeDirection,
        /// A dragged link ends at the new node's item tabs: move the node by half its height.
        offset_to_tabs: bool,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_requested_paste_is_claimed_once_even_if_late() {
        let mut request = PasteRequest::default();
        assert!(!request.claim(0.0));
        request.ask(10.0);
        assert!(request.claim(10.5));
        assert!(!request.claim(10.6));
        // Nothing came: a later Ctrl+V is the user's.
        request.ask(20.0);
        assert!(!request.claim(22.0));
    }
}
