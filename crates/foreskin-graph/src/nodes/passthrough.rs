//! Passthrough nodes (`PassthroughNode.cs`).

use super::{Flags, NodeState};
use crate::quality::ItemQualityPair;

/// Error bits of passthrough nodes.
pub mod passthrough_errors {
    use super::Flags;

    pub const INVALID_LINKS: Flags = Flags(0b1000_0000_0000);
}

#[derive(Debug, Clone)]
pub struct PassthroughNode {
    pub(crate) item: ItemQualityPair,
    errors: Flags,
    pub(super) simple_draw: bool,
}

impl PassthroughNode {
    pub(crate) fn new(item: ItemQualityPair, simple_draw: bool) -> Self {
        Self {
            item,
            errors: Flags::NONE,
            simple_draw,
        }
    }

    pub fn item(&self) -> ItemQualityPair {
        self.item
    }

    pub fn error_set(&self) -> Flags {
        self.errors
    }

    pub fn simple_draw(&self) -> bool {
        self.simple_draw
    }

    pub(super) fn evaluate(&mut self, links_valid: bool, links_connected: bool) -> NodeState {
        self.errors = Flags::NONE;
        if !links_valid {
            self.errors.insert(passthrough_errors::INVALID_LINKS);
        }
        if !self.errors.is_empty() {
            NodeState::Error
        } else if links_connected {
            NodeState::Clean
        } else {
            NodeState::MissingLink
        }
    }

    pub(super) fn error_messages(&self) -> Vec<String> {
        if self.errors.contains(passthrough_errors::INVALID_LINKS) {
            vec!["> Some links are invalid!".to_string()]
        } else {
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    //! The passthrough tests of `ItemQualityNodeDiagnosticsTests.cs`.

    use crate::nodes::{NodeKind, Point};
    use crate::test_util::TestContext;

    #[test]
    fn describe_names_passthrough_node() {
        let mut ctx = TestContext::new();
        let belt = ctx.item("belt");
        let mut graph = ctx.graph();
        let id = graph.create_passthrough_node(&ctx.data, belt, Point::default());

        let text = graph[id].describe(&ctx.data);
        assert_eq!(text, "Passthrough node for: belt (normal)");
        assert!(!text.starts_with("Supply node"));
    }

    #[test]
    fn new_node_uses_graph_default_simple_draw() {
        let mut ctx = TestContext::new();
        let (belt, iron) = (ctx.item("belt"), ctx.item("iron"));
        let mut graph = ctx.graph();
        let simple = |kind: &NodeKind| match kind {
            NodeKind::Passthrough(node) => node.simple_draw(),
            other => panic!("not a passthrough: {other:?}"),
        };

        graph.default_to_simple_passthrough_nodes = false;
        let plain = graph.create_passthrough_node(&ctx.data, belt, Point::default());
        assert!(!simple(graph[plain].kind()));

        graph.default_to_simple_passthrough_nodes = true;
        let simplified = graph.create_passthrough_node(&ctx.data, iron, Point::default());
        assert!(simple(graph[simplified].kind()));

        graph.node_mut(simplified).unwrap().set_simple_draw(false);
        assert!(!simple(graph[simplified].kind()));
    }
}
