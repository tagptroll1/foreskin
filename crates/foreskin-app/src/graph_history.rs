//! Undo and redo of the graph and its annotations (no counterpart in Foreman).
//!
//! A step is a change of the nodes, links or annotations seen at the end of a frame with input.
//! Moving is no step: the snapshots are compared by a key without locations, and undo and
//! redo leave the locations of what exists before and after alone.

use eframe::egui;
use foreskin_graph::annotations::{AnnotationLayer, set_position};
use foreskin_graph::graph::Graph;
use foreskin_graph::save::{Annotation, LinkDocument, NodeDocument, build_graph};
use foreskin_graph::session::Session;

use crate::history::History;
use crate::key_pan;

/// What makes two states the same step-wise: everything but where things are.
#[derive(Debug, Clone, PartialEq)]
struct Key {
    nodes: Vec<NodeDocument>,
    links: Vec<LinkDocument>,
    annotations: Vec<Annotation>,
}

#[derive(Debug, Clone)]
struct Snapshot {
    graph: Graph,
    layer: AnnotationLayer,
    key: Key,
}

impl PartialEq for Snapshot {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl Snapshot {
    fn take(session: &Session, layer: &AnnotationLayer) -> Self {
        let mut document = build_graph(session.graph(), session.data());
        for node in &mut document.nodes {
            node.location = Default::default();
        }
        let mut annotations = layer.to_vec();
        for annotation in &mut annotations {
            set_position(annotation, 0, 0);
        }
        Self {
            graph: session.graph().clone(),
            layer: layer.clone(),
            key: Key {
                nodes: document.nodes,
                links: document.links,
                annotations,
            },
        }
    }
}

#[derive(Debug, Default)]
pub struct GraphHistory {
    history: History<Snapshot>,
    /// Input happened while a button was down; the step is taken once it is up, so a drag
    /// on a widget is one step.
    waiting: bool,
}

impl GraphHistory {
    /// The state `session` and `layer` are in is where undo stops: new, opened or reloaded.
    pub fn reset(&mut self, session: &Session, layer: &AnnotationLayer) {
        self.history.clear();
        self.waiting = false;
        self.history.sync(&Snapshot::take(session, layer));
    }

    /// End of a frame. `input` is whether this frame had input that can edit; with `hold`
    /// (a button is down, a text field has focus, a dialog that can cancel is open) the step
    /// waits until it is over.
    pub fn track(&mut self, session: &Session, layer: &AnnotationLayer, input: bool, hold: bool) {
        if !input && !self.waiting {
            return;
        }
        if hold {
            self.waiting = true;
            return;
        }
        self.waiting = false;
        self.flush(session, layer);
    }

    /// What is now is not a step (settings, rate unit and the like are not undone): the next
    /// step starts from here.
    pub fn rebase(&mut self, session: &Session, layer: &AnnotationLayer) {
        self.waiting = false;
        self.history.refresh(&Snapshot::take(session, layer));
    }

    /// Makes a step of what changed since the last one, if anything did.
    fn flush(&mut self, session: &Session, layer: &AnnotationLayer) {
        let now = Snapshot::take(session, layer);
        if self.history.seen() == Some(&now) {
            // A move: the next step starts from where things are now.
            self.history.refresh(&now);
        } else {
            self.history.commit(&now);
        }
    }

    /// Ctrl+Z; whether anything was undone.
    pub fn undo(&mut self, session: &mut Session, layer: &mut AnnotationLayer) -> bool {
        self.step(session, layer, History::undo)
    }

    /// Ctrl+Shift+Z; whether anything was redone.
    pub fn redo(&mut self, session: &mut Session, layer: &mut AnnotationLayer) -> bool {
        self.step(session, layer, History::redo)
    }

    fn step(
        &mut self,
        session: &mut Session,
        layer: &mut AnnotationLayer,
        walk: fn(&mut History<Snapshot>, &mut Snapshot) -> bool,
    ) -> bool {
        self.waiting = false;
        self.flush(session, layer);
        let mut now = Snapshot::take(session, layer);
        if !walk(&mut self.history, &mut now) {
            return false;
        }
        session.restore_graph(&now.graph);
        layer.restore_from(&now.layer);
        // Positions were kept: what is seen has to carry them too.
        self.history.refresh(&Snapshot::take(session, layer));
        true
    }
}

/// Whether the input of a frame can have edited the graph: clicks and releases, keys, text,
/// paste. Pointer movement alone cannot, so it is not worth a comparison.
pub fn edits_possible(ctx: &egui::Context) -> bool {
    use egui::Event;
    ctx.input(|i| {
        i.events.iter().any(|event| {
            matches!(
                event,
                Event::PointerButton { .. }
                    | Event::Key { .. }
                    | Event::Text(_)
                    | Event::Paste(_)
                    | Event::Cut
                    | Event::Copy
                    | Event::Ime(_)
            )
        })
    })
}

/// Whether the input is still under way, so that the step it makes has to wait: a button
/// is down, a widget has focus or a key that pans is held.
pub fn held(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.pointer.any_down() || key_pan::held(i)) || ctx.memory(|m| m.focused().is_some())
}

#[cfg(test)]
mod tests {
    use foreskin_data::load::{LoadOptions, Preset, load_preset};
    use foreskin_graph::nodes::{NodeId, Point, RateType};
    use foreskin_graph::quality::ItemQualityPair;
    use foreskin_graph::save::ShapeAnnotation;
    use foreskin_graph::session::Grid;

    use super::*;
    use crate::document::Document;
    use crate::settings::store::Settings;

    fn document() -> Document {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/presets");
        let options = LoadOptions {
            load_icons: false,
            filter_recipes: true,
        };
        let preset = Preset::new("Factorio 2.0 Vanilla", dir);
        let data = load_preset(&preset, options, |_, _| {}).unwrap();
        Document::new(data, &Settings::default(), false)
    }

    /// An edit of one frame, as the main window ends it.
    fn frame(document: &mut Document, edit: impl FnOnce(&mut Document)) {
        edit(document);
        document.track_history(true, false);
    }

    fn supplier(document: &mut Document, x: i32) -> NodeId {
        document.edit(|session| {
            let item = session.data().items().get("iron-plate").copied().unwrap();
            let quality = session.data().default_quality();
            session.create_supplier_node(ItemQualityPair::new(item, quality), Point::new(x, 0))
        })
    }

    fn count(document: &Document) -> usize {
        document.session().graph().nodes().count()
    }

    fn location(document: &Document, id: NodeId) -> Point {
        document.session().graph().node(id).unwrap().location
    }

    #[test]
    fn steps_undo_redo_and_a_new_step_clears_redo() {
        let mut document = document();
        assert!(!document.undo(), "nothing to undo");
        assert!(!document.redo(), "nothing to redo");
        frame(&mut document, |d| {
            supplier(d, 0);
        });
        frame(&mut document, |d| {
            supplier(d, 50);
        });
        assert_eq!(count(&document), 2);
        assert!(document.undo());
        assert_eq!(count(&document), 1);
        assert!(document.redo());
        assert_eq!(count(&document), 2);
        assert!(!document.redo());

        assert!(document.undo());
        frame(&mut document, |d| {
            supplier(d, 90);
        });
        assert!(!document.redo(), "a new step drops the redo steps");
        assert_eq!(count(&document), 2);
        assert!(document.undo());
        assert!(document.undo());
        assert!(!document.undo());
        assert_eq!(count(&document), 0);
    }

    #[test]
    fn moves_are_no_steps_and_undo_keeps_positions() {
        let mut document = document();
        let a = supplier(&mut document, 0);
        document.track_history(true, false);
        let b = supplier(&mut document, 100);
        document.track_history(true, false);

        // Dragged: nothing to undo but the two adds.
        frame(&mut document, |d| d.edit(|s| s.set_location(a, Point::new(500, 40))));
        frame(&mut document, |d| d.edit(|s| s.move_nodes(&[b], Point::new(7, 7))));
        assert!(document.undo());
        assert!(document.session().graph().node(b).is_none());
        assert_eq!(location(&document, a), Point::new(500, 40));
        assert!(document.undo());
        assert_eq!(count(&document), 0);
        assert!(!document.undo());

        // Back from nothing, `a` is where it was when it left.
        assert!(document.redo());
        assert_eq!(location(&document, a), Point::new(500, 40));
        // Moved again; `b` comes back where it was when it left, `a` stays.
        frame(&mut document, |d| d.edit(|s| s.set_location(a, Point::new(-30, 5))));
        assert!(document.redo());
        assert_eq!(location(&document, a), Point::new(-30, 5));
        assert_eq!(location(&document, b), Point::new(107, 7));
    }

    #[test]
    fn a_deleted_node_returns_where_it_was_last_moved() {
        let mut document = document();
        let a = supplier(&mut document, 0);
        document.track_history(true, false);
        frame(&mut document, |d| d.edit(|s| s.set_location(a, Point::new(64, 64))));
        frame(&mut document, |d| d.edit(|s| s.delete_nodes(&[a])));
        assert!(document.undo());
        assert_eq!(location(&document, a), Point::new(64, 64));
    }

    #[test]
    fn undo_restores_the_previous_tab_carrier() {
        use foreskin_graph::links::LinkType;
        use foreskin_graph::nodes::CarrierKind;

        let mut document = document();
        let a = supplier(&mut document, 0);
        document.track_history(true, false);
        let tab = document.session().graph().node(a).unwrap().outputs()[0];
        let belt = |document: &Document| {
            let node = document.session().graph().node(a).unwrap();
            let found = node.carrier_override(LinkType::Output, tab);
            found.and_then(|o| o.belt.clone())
        };
        let set = |document: &mut Document, name| {
            let name: Option<&str> = name;
            frame(document, |d| {
                d.edit(|s| s.set_tab_carrier(a, LinkType::Output, tab, CarrierKind::Belt, name));
            });
        };
        set(&mut document, Some("fast-transport-belt"));
        set(&mut document, Some("express-transport-belt"));
        assert_eq!(belt(&document).as_deref(), Some("express-transport-belt"));
        assert!(document.undo());
        assert_eq!(belt(&document).as_deref(), Some("fast-transport-belt"));
        assert!(document.undo());
        assert_eq!(belt(&document), None);
        assert!(document.redo());
        assert_eq!(belt(&document).as_deref(), Some("fast-transport-belt"));
    }

    #[test]
    fn deleting_many_nodes_is_one_step() {
        let mut document = document();
        let ids: Vec<_> = (0..5).map(|x| supplier(&mut document, x * 10)).collect();
        document.track_history(true, false);
        frame(&mut document, |d| d.edit(|s| s.delete_nodes(&ids)));
        assert_eq!(count(&document), 0);
        assert!(document.undo());
        assert_eq!(count(&document), 5);
        assert!(document.redo());
        assert_eq!(count(&document), 0);
    }

    #[test]
    fn pasting_many_nodes_is_one_step() {
        let mut document = document();
        let ids: Vec<_> = (0..3).map(|x| supplier(&mut document, x * 10)).collect();
        document.track_history(true, false);
        let text = document.edit(|s| s.copy(&ids, &[]));
        frame(&mut document, |d| {
            d.edit(|s| s.paste(&text, Point::new(0, 200), Grid::default()).unwrap());
        });
        assert_eq!(count(&document), 6);
        assert!(document.undo());
        assert_eq!(count(&document), 3);
        assert!(document.redo());
        assert_eq!(count(&document), 6);
    }

    #[test]
    fn a_drag_over_frames_is_one_step() {
        let mut document = document();
        let id = supplier(&mut document, 0);
        document.track_history(true, false);
        document.edit(|s| s.set_rate_type(id, RateType::Manual));
        document.track_history(true, false);
        // The button stays down while the value changes; the step comes with the release.
        for value in [1.0, 2.0, 3.0, 4.0] {
            document.edit(|s| s.set_desired_set_value(id, value));
            document.track_history(true, true);
        }
        document.track_history(true, false);
        assert!(document.undo());
        let node = document.session().graph().node(id).unwrap();
        assert_eq!(node.rate_type(), RateType::Manual);
        assert_ne!(node.desired_set_value(), 4.0);
        assert!(document.undo());
        assert_eq!(document.session().graph().node(id).unwrap().rate_type(), RateType::Auto);
        assert!(document.undo());
        assert_eq!(count(&document), 0);
        assert!(!document.undo());
    }

    #[test]
    fn annotations_are_steps_and_keep_their_position() {
        let mut document = document();
        let shape = ShapeAnnotation {
            x: 10,
            ..ShapeAnnotation::default()
        };
        let id = document.annotations_mut().push(Annotation::Shape(shape));
        document.track_history(true, false);
        frame(&mut document, |d| {
            if let Some(Annotation::Shape(shape)) = d.annotations_mut().get_mut(id) {
                shape.x = 300;
            }
        });
        frame(&mut document, |d| {
            d.annotations_mut().remove(id);
        });
        assert!(document.undo());
        let Some(Annotation::Shape(back)) = document.annotations().get(id) else {
            panic!("annotation is back");
        };
        assert_eq!(back.x, 300);
        assert!(document.redo());
        assert!(document.annotations().is_empty());
        assert!(document.undo());
        // The move was no step: the next one is the add.
        assert!(document.undo());
        assert!(document.annotations().is_empty());
        assert!(!document.undo());
    }

    #[test]
    fn a_cancelled_properties_window_leaves_no_step_and_ok_one() {
        let mut document = document();
        supplier(&mut document, 0);
        document.track_history(true, false);
        // "Add" then tweaks with the window open (held), then Cancel removes it.
        let id = document
            .annotations_mut()
            .push(Annotation::Shape(ShapeAnnotation::default()));
        document.track_history(true, true);
        if let Some(Annotation::Shape(shape)) = document.annotations_mut().get_mut(id) {
            shape.border_width = 7;
        }
        document.track_history(true, true);
        document.annotations_mut().remove(id);
        document.track_history(true, false);
        assert!(document.undo(), "undoes the supplier");
        assert_eq!(count(&document), 0);
        assert!(document.annotations().is_empty());
        assert!(!document.undo());

        // OK: the add and the tweaks are one step.
        assert!(document.redo());
        let id = document
            .annotations_mut()
            .push(Annotation::Shape(ShapeAnnotation::default()));
        document.track_history(true, true);
        if let Some(Annotation::Shape(shape)) = document.annotations_mut().get_mut(id) {
            shape.border_width = 7;
        }
        document.track_history(true, true);
        document.track_history(true, false);
        assert!(document.undo());
        assert!(document.annotations().is_empty());
        assert_eq!(count(&document), 1);
    }

    #[test]
    fn a_rebase_is_no_step() {
        let mut document = document();
        let id = supplier(&mut document, 0);
        document.track_history(true, false);
        document.edit(|s| s.set_rate_type(id, RateType::Manual));
        document.rebase_history();
        document.track_history(true, false);
        assert!(document.undo());
        assert_eq!(count(&document), 0);
        assert!(!document.undo());
    }

    #[test]
    fn undo_to_the_saved_state_is_not_dirty() {
        let mut document = document();
        frame(&mut document, |d| {
            supplier(d, 0);
        });
        assert!(document.dirty());
        assert!(document.undo());
        assert!(!document.dirty());
        assert!(document.redo());
        assert!(document.dirty());
    }

    #[test]
    fn reloading_clears_the_steps() {
        let mut old = document();
        frame(&mut old, |d| {
            supplier(d, 0);
        });
        let saved = old.viewer_document();
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/presets");
        let options = LoadOptions {
            load_icons: false,
            filter_recipes: true,
        };
        let data = load_preset(&Preset::new("Factorio 2.0 Vanilla", dir), options, |_, _| {}).unwrap();
        let mut reloaded = Document::reload(data, &Settings::default(), false, &old, &saved).unwrap();
        assert_eq!(count(&reloaded), 1);
        assert!(!reloaded.undo());
        assert_eq!(count(&reloaded), 1);
    }

    #[test]
    fn a_new_document_starts_without_steps() {
        let mut document = document();
        frame(&mut document, |d| {
            supplier(d, 0);
        });
        let mut fresh = self::document();
        assert!(!fresh.undo());
        assert_eq!(count(&fresh), 0);
    }
}
