//! The Key Nodes tab (`LoadUnfilteredKeyNodesList`).

use foreskin_data::model::{DataCache, DataObject};

use super::table::{Cell, NodeClass, Row, RowIcon, Table, TableKind};
use crate::graph::Graph;
use crate::nodes::NodeKind;
use crate::session::double_to_string;

pub(super) fn key_node_table(graph: &Graph, data: &DataCache) -> Table {
    let mut rows = Vec::new();
    for node in graph.nodes().filter(|n| n.is_key_node()) {
        let id = node.id();
        let (icon, text, class) = match node.kind() {
            NodeKind::Consumer(n) => (
                RowIcon::Item(n.item()),
                n.item().friendly_name(data),
                NodeClass::Consumer,
            ),
            NodeKind::Supplier(n) => (
                RowIcon::Item(n.item()),
                n.item().friendly_name(data),
                NodeClass::Supplier,
            ),
            NodeKind::Passthrough(n) => (
                RowIcon::Item(n.item()),
                n.item().friendly_name(data),
                NodeClass::Passthrough,
            ),
            NodeKind::Recipe(n) => (
                RowIcon::Recipe(n.recipe()),
                data[n.recipe().recipe].friendly_name().to_string(),
                NodeClass::Recipe,
            ),
            NodeKind::Spoil(n) => (
                RowIcon::Item(n.input()),
                format!("{} spoiling", n.input().friendly_name(data)),
                NodeClass::Spoil,
            ),
            NodeKind::Plant(n) => (
                RowIcon::Item(n.seed()),
                format!("{} planting", n.seed().friendly_name(data)),
                NodeClass::Plant,
            ),
        };
        let kind_text = match class {
            NodeClass::Consumer => "Consumer",
            NodeClass::Supplier => "Supplier",
            NodeClass::Passthrough => "Passthrough",
            NodeClass::Recipe => "Recipe",
            NodeClass::Spoil => "Spoil",
            NodeClass::Plant => "Plant",
        };
        let mut cells = vec![
            Cell::text(kind_text),
            Cell::text(text.clone()),
            Cell::text(node.key_node_title()),
        ];
        if class == NodeClass::Recipe {
            let count = graph.actual_set_value(data, id);
            cells.push(Cell::number("-", 0.0));
            cells.push(Cell::number(double_to_string(count), count));
        } else {
            let rate = graph.actual_rate(id);
            cells.push(Cell::number(double_to_string(rate), rate));
            cells.push(Cell::number("-", 0.0));
        }
        rows.push(Row {
            key: text,
            icon,
            available: true,
            cells,
            flow: None,
            node: Some((id, class)),
        });
    }
    Table::new(TableKind::KeyNodes, rows)
}
