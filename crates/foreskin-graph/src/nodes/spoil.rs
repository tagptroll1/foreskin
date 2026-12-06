//! Spoil nodes (`SpoilNode.cs`): an item turning into its spoil result. Their set value is
//! the number of inventory slots the item takes up while it spoils.

use foreskin_data::model::{DataCache, DataObject, ItemId};

use super::{Flags, NodeState};
use crate::quality::ItemQualityPair;

/// Error bits of spoil nodes.
pub mod spoil_errors {
    use super::Flags;

    pub const ITEM_DOESNT_SPOIL: Flags = Flags(0b0000_0000_0001);
    pub const INVALID_SPOIL_RESULT: Flags = Flags(0b0000_0000_0010);
    pub const INPUT_ITEM_MISSING: Flags = Flags(0b0000_0000_0100);
    pub const OUTPUT_ITEM_MISSING: Flags = Flags(0b0000_0000_1000);
    pub const QUALITY_MISSING: Flags = Flags(0b0000_0001_0000);
    pub const INVALID_LINKS: Flags = Flags(0b1000_0000_0000);
}

#[derive(Debug, Clone)]
pub struct SpoilNode {
    pub(crate) input: ItemQualityPair,
    pub(crate) output: ItemQualityPair,
    errors: Flags,
}

impl SpoilNode {
    /// The output has the quality of the input.
    pub(crate) fn new(input: ItemQualityPair, output: ItemId) -> Self {
        Self {
            input,
            output: ItemQualityPair::new(output, input.quality),
            errors: Flags::NONE,
        }
    }

    pub fn input(&self) -> ItemQualityPair {
        self.input
    }

    pub fn output(&self) -> ItemQualityPair {
        self.output
    }

    pub fn error_set(&self) -> Flags {
        self.errors
    }

    /// What the input item spoils into now, at the input's quality.
    pub fn correct_output(&self, data: &DataCache) -> Option<ItemQualityPair> {
        data[self.input.item]
            .spoil_result
            .map(|item| ItemQualityPair::new(item, self.input.quality))
    }

    /// Points the node at the current spoil result of its input; true if that changed the
    /// output (the caller then drops the output links).
    pub(crate) fn update_spoil_result(&mut self, data: &DataCache) -> bool {
        match self.correct_output(data) {
            Some(output) if output != self.output => {
                self.output = output;
                true
            }
            _ => false,
        }
    }

    /// Inventory slots taken up at the solved rate (per second): the rate times the time an
    /// item takes to spoil, divided by the stack size.
    pub fn actual_set_value(&self, data: &DataCache, actual_rate_per_sec: f64) -> f64 {
        actual_rate_per_sec * self.spoilage_time(data) / self.stack_size(data)
    }

    /// The rate (per second) that fills `slots` inventory slots.
    pub fn desired_rate_per_sec(&self, data: &DataCache, slots: f64) -> f64 {
        slots * self.stack_size(data) / self.spoilage_time(data)
    }

    fn spoilage_time(&self, data: &DataCache) -> f64 {
        data[self.input.item].spoilage_time(self.input.quality)
    }

    fn stack_size(&self, data: &DataCache) -> f64 {
        f64::from(data[self.input.item].stack_size)
    }

    pub(super) fn evaluate(&mut self, data: &DataCache, links_valid: bool, links_connected: bool) -> NodeState {
        let input = &data[self.input.item];
        self.errors = Flags::NONE;

        if input.spoil_result.is_none() {
            self.errors.insert(spoil_errors::ITEM_DOESNT_SPOIL);
        }
        if input.spoil_result != Some(self.output.item) {
            self.errors.insert(spoil_errors::INVALID_SPOIL_RESULT);
        }
        if input.is_missing {
            self.errors.insert(spoil_errors::INPUT_ITEM_MISSING);
        }
        if data[self.output.item].is_missing {
            self.errors.insert(spoil_errors::OUTPUT_ITEM_MISSING);
        }
        if data[self.input.quality].is_missing || data[self.output.quality].is_missing {
            self.errors.insert(spoil_errors::QUALITY_MISSING);
        }
        if !links_valid {
            self.errors.insert(spoil_errors::INVALID_LINKS);
        }

        if !self.errors.is_empty() {
            NodeState::Error
        } else if links_connected {
            NodeState::Clean
        } else {
            NodeState::MissingLink
        }
    }

    pub(super) fn error_messages(&self, data: &DataCache) -> Vec<String> {
        let mut errors = Vec::new();
        let item = data[self.input.item].friendly_name();
        if self.errors.contains(spoil_errors::INPUT_ITEM_MISSING) {
            errors.push(format!("> Item \"{item}\" doesnt exist in preset!"));
        }
        if self.errors.contains(spoil_errors::OUTPUT_ITEM_MISSING) {
            let output = data[self.output.item].friendly_name();
            errors.push(format!("> Spoilage Item \"{output}\" doesnt exist in preset!"));
        }
        if self.errors.contains(spoil_errors::ITEM_DOESNT_SPOIL) {
            errors.push(format!("> Item \"{item}\" doesnt spoil!"));
        }
        if self.errors.contains(spoil_errors::INVALID_SPOIL_RESULT) {
            errors.push(format!("> Spoil result for item \"{item}\" doesnt match preset!"));
        }
        if self.errors.contains(spoil_errors::QUALITY_MISSING) {
            let quality = data[self.input.quality].friendly_name();
            errors.push(format!("> Quality \"{quality}\" doesnt exist in preset!"));
        }
        if self.errors.contains(spoil_errors::INVALID_LINKS) {
            errors.push("> Some links are invalid!".to_string());
        }
        errors
    }
}

#[cfg(test)]
mod tests {
    //! The two spoil tests of `ItemQualityNodeDiagnosticsTests.cs`, and the spoil node's values.

    use super::*;
    use crate::graph::GraphError;
    use crate::nodes::{NodeKind, Point, Resolution};
    use crate::test_util::TestContext;

    /// `fresh` spoils into `rotten`; a stack of 100 takes 600 seconds.
    fn wired() -> (TestContext, ItemQualityPair, ItemQualityPair) {
        let mut ctx = TestContext::new();
        let fresh = ctx.item("fresh");
        let rotten = ctx.item("rotten");
        ctx.data[fresh.item].spoil_result = Some(rotten.item);
        ctx.data[fresh.item].stack_size = 100;
        ctx.data[fresh.item].spoilage_times.insert(fresh.quality, 600.0);
        (ctx, fresh, rotten)
    }

    fn spoil_node(kind: &NodeKind) -> &SpoilNode {
        match kind {
            NodeKind::Spoil(node) => node,
            other => panic!("not a spoil node: {other:?}"),
        }
    }

    #[test]
    fn to_string_includes_input_output_and_qualities() {
        let (ctx, fresh, rotten) = wired();
        let mut graph = ctx.graph();
        let id = graph.create_spoil_node(&ctx.data, fresh, rotten.item, Point::default());

        let text = graph[id].describe(&ctx.data);
        assert!(text.contains("fresh") && text.contains("rotten") && text.contains("normal"));
        assert_eq!(text, "Spoil node for: fresh (normal) to rotten (normal)");
        assert_eq!(graph[id].inputs(), [fresh]);
        assert_eq!(graph[id].outputs(), [rotten]);
    }

    #[test]
    fn invalid_spoil_result_message_describes_mismatch() {
        let (mut ctx, fresh, _) = wired();
        let other = ctx.item("other");
        let mut graph = ctx.graph();
        let id = graph.create_spoil_node(&ctx.data, fresh, other.item, Point::default());

        let node = spoil_node(graph[id].kind());
        assert_eq!(node.error_set(), spoil_errors::INVALID_SPOIL_RESULT);
        let errors = graph[id].errors(&ctx.data);
        assert_eq!(errors, ["> Spoil result for item \"fresh\" doesnt match preset!"]);
        assert!(errors[0].contains("doesnt match") && !errors[0].contains("doesnt exist in preset"));
        assert_eq!(graph.error_resolutions(id), [Resolution::UpdateSpoilResult]);
    }

    #[test]
    fn set_value_is_inventory_slots() {
        let (ctx, fresh, rotten) = wired();
        let mut graph = ctx.graph();
        let id = graph.create_spoil_node_for(&ctx.data, fresh, Point::default()).unwrap();
        assert_eq!(spoil_node(graph[id].kind()).output(), rotten);
        assert_eq!(graph.set_value_description(id), "Number of inventory slots");
        assert_eq!(graph.max_desired_set_value(id), 1e6);

        // One item per second spoils for 600 s in stacks of 100: 6 slots.
        graph.set_solved_rate(id, 1.0);
        assert_eq!(graph.actual_set_value(&ctx.data, id), 6.0);
        // 10 slots hold 1000 items, which spoil over 600 s.
        graph.set_desired_set_value(&ctx.data, id, 10.0);
        assert_eq!(graph.desired_set_value(&ctx.data, id), 10.0);
        assert_eq!(graph.desired_rate_per_sec(&ctx.data, id), 1000.0 / 600.0);
        // Same rate in and out.
        assert_eq!(graph.consume_rate(id, fresh), Some(1.0));
        assert_eq!(graph.supply_rate(id, rotten), Some(1.0));
        assert_eq!(graph[id].input_rate_for(fresh), Some(1.0));
        assert_eq!(graph[id].output_rate_for(rotten), Some(1.0));
    }

    #[test]
    fn an_item_that_does_not_spoil_has_no_node() {
        let (mut ctx, _, _) = wired();
        let stone = ctx.item("stone");
        let mut graph = ctx.graph();
        assert_eq!(
            graph.create_spoil_node_for(&ctx.data, stone, Point::default()),
            Err(GraphError::NoSpoilResult(stone.item))
        );
    }

    #[test]
    fn missing_things_are_errors_with_delete_as_the_fix() {
        let (mut ctx, fresh, rotten) = wired();
        let mut graph = ctx.graph();
        let id = graph.create_spoil_node(&ctx.data, fresh, rotten.item, Point::default());
        assert_eq!(graph[id].state(), crate::nodes::NodeState::MissingLink);

        ctx.data[fresh.item].is_missing = true;
        ctx.data[rotten.item].is_missing = true;
        ctx.data[fresh.quality].is_missing = true;
        graph.update_node_states(&ctx.data, false);
        assert_eq!(graph[id].state(), crate::nodes::NodeState::Error);
        assert_eq!(
            graph[id].errors(&ctx.data),
            [
                "> Item \"fresh\" doesnt exist in preset!",
                "> Spoilage Item \"rotten\" doesnt exist in preset!",
                "> Quality \"Normal\" doesnt exist in preset!",
            ]
        );
        assert_eq!(graph.error_resolutions(id), [Resolution::DeleteNode]);
        assert!(graph[id].warnings(&ctx.data).is_empty());
    }

    #[test]
    fn updating_the_spoil_result_drops_the_output_links() {
        let (mut ctx, fresh, rotten) = wired();
        let other = ctx.item("other");
        let mut graph = ctx.graph();
        let id = graph.create_spoil_node(&ctx.data, fresh, rotten.item, Point::default());
        let consumer = graph.create_consumer_node(&ctx.data, rotten, Point::default());
        graph.create_link(&ctx.data, id, consumer, rotten).unwrap();

        // The preset now says it spoils into something else.
        ctx.data[fresh.item].spoil_result = Some(other.item);
        graph.update_node_states(&ctx.data, false);
        assert_eq!(graph.error_resolutions(id), [Resolution::UpdateSpoilResult]);

        graph
            .apply_resolution(&ctx.data, id, Resolution::UpdateSpoilResult)
            .unwrap();
        assert_eq!(spoil_node(graph[id].kind()).output(), other);
        assert_eq!(graph.links().count(), 0);
        assert!(graph.error_resolutions(id).is_empty());
        assert!(spoil_node(graph[id].kind()).error_set().is_empty());
    }
}
