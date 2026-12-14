//! The floating node editors a left click opens (`ProductionGraphViewer.EditNode`):
//! [`recipe`] for recipe nodes, [`flow`] for all others. Their commands go to the session,
//! which recalculates.

pub mod flow;
mod flow_view;
pub mod layout;
pub mod number;
pub mod recipe;
pub(crate) mod widgets;
mod window;

#[cfg(test)]
mod tests;

use foreskin_graph::nodes::{NodeId, NodeKind};
use foreskin_graph::session::Session;

use flow::FlowEditor;
use layout::ScreenRect;
use recipe::RecipeEditor;

#[derive(Debug, Clone, PartialEq)]
pub enum Editor {
    Recipe(RecipeEditor),
    Flow(FlowEditor),
}

impl Editor {
    pub fn node(&self) -> NodeId {
        match self {
            Self::Recipe(editor) => editor.node,
            Self::Flow(editor) => editor.node,
        }
    }
}

#[derive(Debug)]
struct Open {
    editor: Editor,
    /// Of the session, which node ids belong to.
    epoch: u32,
    /// Where the panel and the recipe card go, once the panel has been measured.
    placed: Option<(ScreenRect, Option<ScreenRect>)>,
    /// Counts opens, so each gets its own egui memory.
    serial: u64,
    /// The panel has been laid out once, so its size can be measured.
    warmed: bool,
}

impl Open {
    fn id(&self) -> eframe::egui::Id {
        eframe::egui::Id::unique(("node-editor", self.serial))
    }
}

/// The editor that is open, if any.
#[derive(Debug, Default)]
pub struct Editors {
    open: Option<Open>,
    opened: u64,
}

impl Editors {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn editor(&self) -> Option<&Editor> {
        self.open.as_ref().map(|open| &open.editor)
    }

    pub fn open(&mut self, session: &mut Session, node: NodeId) {
        let found = session.graph().node(node);
        let is_recipe = found.is_some_and(|n| matches!(n.kind(), NodeKind::Recipe(_)));
        let editor = if is_recipe {
            RecipeEditor::open(session, node).map(Editor::Recipe)
        } else {
            FlowEditor::open(session, node).map(Editor::Flow)
        };
        let epoch = session.epoch();
        self.opened += 1;
        let serial = self.opened;
        self.open = editor.map(|editor| Open {
            editor,
            epoch,
            placed: None,
            serial,
            warmed: false,
        });
    }

    /// Closes the editor and recalculates, as C# does when the panel goes away.
    pub fn close(&mut self, session: &mut Session) {
        if self.open.take().is_some() {
            session.recalculate();
        }
    }

    /// Forgets the editor with its document.
    pub fn discard(&mut self) {
        self.open = None;
    }
}
