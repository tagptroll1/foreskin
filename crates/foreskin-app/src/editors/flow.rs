//! The state of the flow editor (`EditFlowPanel`), used by every node but recipe nodes, and
//! the session commands its controls issue.

use foreskin_graph::nodes::{NodeId, NodeKind, RateType};
use foreskin_graph::session::Session;

/// What a control of the flow editor does.
#[derive(Debug, Clone, PartialEq)]
pub enum FlowCommand {
    RateType(RateType),
    /// The rate input (spoil and plant nodes: slots and tiles).
    Value(f64),
    SimpleDraw(bool),
    KeyNode(bool),
    Title(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlowEditor {
    pub node: NodeId,
    pub value: f64,
    pub max: f64,
    /// The text of the title input.
    pub title: String,
}

impl FlowEditor {
    /// `None` if the node is gone. As in C#, filling in the input writes it back, so an auto
    /// node takes its current value as the one set.
    pub fn open(session: &mut Session, node: NodeId) -> Option<Self> {
        let graph = session.graph();
        let found = graph.node(node)?;
        let data = session.data();
        let max = graph.max_desired_set_value(node) * graph.rate_unit.multiplier();
        let value = match found.rate_type() {
            RateType::Auto => graph.actual_set_value(data, node),
            RateType::Manual => graph.desired_set_value(data, node),
        }
        .min(max)
        .max(0.0);
        let mut editor = Self {
            node,
            value,
            max,
            title: found.key_node_title().to_string(),
        };
        editor.apply(session, FlowCommand::Value(value));
        Some(editor)
    }

    pub fn apply(&mut self, session: &mut Session, command: FlowCommand) {
        let id = self.node;
        let Some(node) = session.graph().node(id) else {
            return;
        };
        match command {
            FlowCommand::RateType(rate_type) => {
                if node.rate_type() != rate_type {
                    session.set_rate_type(id, rate_type);
                }
            }
            FlowCommand::Value(value) => {
                self.value = value.min(self.max).max(0.0);
                if session.graph().desired_set_value(session.data(), id) != self.value {
                    session.set_desired_set_value(id, self.value);
                }
            }
            FlowCommand::SimpleDraw(simple) => session.set_simple_draw(&[id], simple),
            FlowCommand::KeyNode(key_node) => {
                session.set_key_node(id, key_node);
                if let Some(node) = session.graph().node(id) {
                    self.title = node.key_node_title().to_string();
                }
            }
            FlowCommand::Title(title) => {
                session.set_key_node_title(id, &title);
                self.title = title;
            }
        }
    }

    /// `None` for nodes other than passthroughs, which have no such check box.
    pub fn simple_draw(&self, session: &Session) -> Option<bool> {
        match session.graph().node(self.node)?.kind() {
            NodeKind::Passthrough(passthrough) => Some(passthrough.simple_draw()),
            _ => None,
        }
    }
}
