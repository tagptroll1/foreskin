//! Supplier and consumer nodes, which share their error and warning rules
//! (`SupplierNode.cs`, `ConsumerNode.cs`, `ItemQualityNodeState.cs`,
//! `ItemQualityNodeMessages.cs`).

use foreskin_data::model::{DataCache, DataObject};

use super::{Flags, NodeState};
use crate::quality::ItemQualityPair;

/// Error bits of supplier and consumer nodes.
pub mod item_errors {
    use super::Flags;

    pub const ITEM_MISSING: Flags = Flags(0b0000_0000_0001);
    pub const QUALITY_MISSING: Flags = Flags(0b0000_0000_0010);
    pub const INVALID_LINKS: Flags = Flags(0b1000_0000_0000);
}

/// Warning bits of supplier and consumer nodes.
pub mod item_warnings {
    use super::Flags;

    pub const ITEM_UNAVAILABLE: Flags = Flags(0b0000_0000_0001);
    pub const ITEM_DISABLED: Flags = Flags(0b0000_0000_0010);
    pub const QUALITY_UNAVAILABLE: Flags = Flags(0b0000_0000_0100);
    pub const QUALITY_DISABLED: Flags = Flags(0b0000_0000_1000);
}

#[derive(Debug, Clone)]
pub struct ItemNode {
    pub(crate) item: ItemQualityPair,
    errors: Flags,
    warnings: Flags,
}

impl ItemNode {
    pub(crate) fn new(item: ItemQualityPair) -> Self {
        Self {
            item,
            errors: Flags::NONE,
            warnings: Flags::NONE,
        }
    }

    /// The item supplied or consumed.
    pub fn item(&self) -> ItemQualityPair {
        self.item
    }

    pub fn error_set(&self) -> Flags {
        self.errors
    }

    pub fn warning_set(&self) -> Flags {
        self.warnings
    }

    /// Warnings are only collected for a node without errors.
    pub(super) fn evaluate(&mut self, data: &DataCache, links_valid: bool, links_connected: bool) -> NodeState {
        let item = &data[self.item.item];
        let quality = &data[self.item.quality];
        self.errors = Flags::NONE;
        self.warnings = Flags::NONE;

        if item.is_missing {
            self.errors.insert(item_errors::ITEM_MISSING);
        }
        if !quality.available {
            self.errors.insert(item_errors::QUALITY_MISSING);
        }
        if !links_valid {
            self.errors.insert(item_errors::INVALID_LINKS);
        }
        if !self.errors.is_empty() {
            return NodeState::Error;
        }

        if !quality.enabled() {
            self.warnings.insert(item_warnings::QUALITY_DISABLED);
        }
        if !item.available {
            self.warnings.insert(item_warnings::ITEM_UNAVAILABLE);
        }
        if !item.enabled() {
            self.warnings.insert(item_warnings::ITEM_DISABLED);
        }
        if !self.warnings.is_empty() {
            return NodeState::Warning;
        }

        if links_connected {
            NodeState::Clean
        } else {
            NodeState::MissingLink
        }
    }

    pub(super) fn error_messages(&self, data: &DataCache) -> Vec<String> {
        error_messages(data, self.item, self.errors)
    }

    pub(super) fn warning_messages(&self, data: &DataCache) -> Vec<String> {
        warning_messages(data, self.item, self.warnings)
    }
}

fn error_messages(data: &DataCache, pair: ItemQualityPair, set: Flags) -> Vec<String> {
    let mut errors = Vec::new();
    if set.contains(item_errors::ITEM_MISSING) {
        let name = data[pair.item].friendly_name();
        errors.push(format!("> Item \"{name}\" doesnt exist in preset!"));
    }
    if set.contains(item_errors::QUALITY_MISSING) {
        let name = data[pair.quality].friendly_name();
        errors.push(format!("> Quality \"{name}\" doesnt exist in preset!"));
    }
    if set.contains(item_errors::INVALID_LINKS) {
        errors.push("> Some links are invalid!".to_string());
    }
    errors
}

fn warning_messages(data: &DataCache, pair: ItemQualityPair, set: Flags) -> Vec<String> {
    let mut warnings = Vec::new();
    let quality = data[pair.quality].friendly_name();
    let item = data[pair.item].friendly_name();
    if set.contains(item_warnings::QUALITY_UNAVAILABLE) {
        warnings.push(format!("> Quality \"{quality}\" isnt available in regular gameplay."));
    } else if set.contains(item_warnings::QUALITY_DISABLED) {
        warnings.push(format!("> Quality \"{quality}\" isnt currently enabled."));
    }
    if set.contains(item_warnings::ITEM_DISABLED) {
        warnings.push(format!("> Item \"{item}\" isnt currently enabled."));
    }
    if set.contains(item_warnings::ITEM_UNAVAILABLE) {
        warnings.push(format!("> Item \"{item}\" is unavailable in regular play."));
    }
    warnings
}

#[cfg(test)]
mod tests {
    //! Port of `ItemQualityNodeDiagnosticsTests.cs` (its two spoil node tests come with the
    //! spoil node).

    use super::*;
    use crate::nodes::{NodeKind, Point};
    use crate::test_util::TestContext;

    fn item_node(kind: &NodeKind) -> &ItemNode {
        match kind {
            NodeKind::Supplier(node) | NodeKind::Consumer(node) => node,
            other => panic!("not a supplier or consumer: {other:?}"),
        }
    }

    #[test]
    fn supplier_and_consumer_same_error_state_when_quality_not_available() {
        let mut ctx = TestContext::new();
        ctx.data[ctx.quality].available = false;
        let iron = ctx.item("iron");
        let mut graph = ctx.graph();
        let supplier = graph.create_supplier_node(&ctx.data, iron, Point::default());
        let consumer = graph.create_consumer_node(&ctx.data, iron, Point::default());

        let (supplier, consumer) = (&graph[supplier], &graph[consumer]);
        assert_eq!(supplier.state(), NodeState::Error);
        assert_eq!(consumer.state(), NodeState::Error);
        assert_eq!(
            item_node(supplier.kind()).error_set(),
            item_node(consumer.kind()).error_set()
        );
        for node in [supplier, consumer] {
            let errors = node.errors(&ctx.data);
            assert_eq!(errors, ["> Quality \"Normal\" doesnt exist in preset!"]);
        }
    }

    #[test]
    fn supplier_and_consumer_same_warning_state_when_item_disabled() {
        let mut ctx = TestContext::new();
        let pair = ctx.item("iron");
        ctx.data[pair.item].set_enabled(false);
        let mut graph = ctx.graph();
        let supplier = graph.create_supplier_node(&ctx.data, pair, Point::default());
        let consumer = graph.create_consumer_node(&ctx.data, pair, Point::default());

        let (supplier, consumer) = (&graph[supplier], &graph[consumer]);
        assert_eq!(supplier.state(), NodeState::Warning);
        assert_eq!(consumer.state(), NodeState::Warning);
        assert_eq!(
            item_node(supplier.kind()).warning_set(),
            item_node(consumer.kind()).warning_set()
        );
        for node in [supplier, consumer] {
            let warnings = node.warnings(&ctx.data);
            assert_eq!(warnings, ["> Item \"iron\" isnt currently enabled."]);
        }
    }

    #[test]
    fn item_disabled_message_uses_item_friendly_name() {
        let mut ctx = TestContext::new();
        let pair = ctx.item("iron-ore");

        let warnings = warning_messages(&ctx.data, pair, item_warnings::ITEM_DISABLED);

        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("iron-ore"));
        assert!(!warnings[0].contains("Normal"));
    }

    #[test]
    fn all_messages_in_csharp_order() {
        let mut ctx = TestContext::new();
        let pair = ctx.item("iron");
        let all = Flags(u16::MAX);

        assert_eq!(
            error_messages(&ctx.data, pair, all),
            [
                "> Item \"iron\" doesnt exist in preset!",
                "> Quality \"Normal\" doesnt exist in preset!",
                "> Some links are invalid!",
            ]
        );
        // "Unavailable" hides "disabled" for the quality.
        assert_eq!(
            warning_messages(&ctx.data, pair, all),
            [
                "> Quality \"Normal\" isnt available in regular gameplay.",
                "> Item \"iron\" isnt currently enabled.",
                "> Item \"iron\" is unavailable in regular play.",
            ]
        );
        assert_eq!(
            warning_messages(&ctx.data, pair, item_warnings::QUALITY_DISABLED),
            ["> Quality \"Normal\" isnt currently enabled."]
        );
    }

    #[test]
    fn missing_and_unavailable_items() {
        let mut ctx = TestContext::new();
        let pair = ctx.item("iron");
        ctx.data[pair.item].available = false;
        ctx.data[ctx.quality].set_enabled(false);
        let mut graph = ctx.graph();
        let id = graph.create_supplier_node(&ctx.data, pair, Point::default());
        let set = item_node(graph[id].kind()).warning_set();
        assert!(set.contains(item_warnings::ITEM_UNAVAILABLE));
        assert!(set.contains(item_warnings::QUALITY_DISABLED));
        assert!(!set.contains(item_warnings::ITEM_DISABLED));

        ctx.data[pair.item].is_missing = true;
        graph.update_node_states(&ctx.data, false);
        assert_eq!(graph[id].state(), NodeState::Error);
        assert_eq!(item_node(graph[id].kind()).error_set(), item_errors::ITEM_MISSING);
        assert!(item_node(graph[id].kind()).warning_set().is_empty());
    }
}
