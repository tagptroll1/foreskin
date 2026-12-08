//! The controls of the flow editor. Drawing only: clicks come back as [`FlowCommand`]s.

use eframe::egui::Ui;
use foreskin_graph::nodes::RateType;
use foreskin_graph::session::Session;

use super::flow::{FlowCommand, FlowEditor};
use super::widgets::number;

pub fn show(ui: &mut Ui, editor: &FlowEditor, session: &Session) -> Vec<FlowCommand> {
    let mut commands = Vec::new();
    let Some(node) = session.graph().node(editor.node) else {
        return commands;
    };
    let manual = node.rate_type() == RateType::Manual;
    ui.label(session.graph().set_value_description(editor.node));
    ui.horizontal(|ui| {
        if ui.radio(!manual, "Auto").clicked() {
            commands.push(FlowCommand::RateType(RateType::Auto));
        }
        if ui.radio(manual, "Fixed").clicked() {
            commands.push(FlowCommand::RateType(RateType::Manual));
        }
        ui.add_enabled_ui(manual, |ui| {
            if let Some(value) = number(ui, editor.value, editor.max, 1.0, 4) {
                commands.push(FlowCommand::Value(value));
            }
        });
    });
    if let Some(mut simple) = editor.simple_draw(session)
        && ui.checkbox(&mut simple, "Simplify throughput node").changed()
    {
        commands.push(FlowCommand::SimpleDraw(simple));
    }
    let mut key_node = node.is_key_node();
    if ui.checkbox(&mut key_node, "Key Node").changed() {
        commands.push(FlowCommand::KeyNode(key_node));
    }
    if node.is_key_node() {
        ui.horizontal(|ui| {
            ui.label("Title:");
            let mut title = editor.title.clone();
            if ui.text_edit_singleline(&mut title).changed() {
                commands.push(FlowCommand::Title(title));
            }
        });
    }
    commands
}
