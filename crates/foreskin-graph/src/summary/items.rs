//! The Items/Fluids tab (`LoadUnfilteredItemLists`): what each item does in the graph.

use std::cmp::Ordering;
use std::collections::HashMap;

use foreskin_data::model::{DataCache, DataObject};

use super::table::{Cell, ItemFlow, Row, RowIcon, Table, TableKind, row_key};
use crate::graph::Graph;
use crate::links::LinkId;
use crate::nodes::NodeKind;
use crate::quality::ItemQualityPair;
use crate::session::double_to_string;

/// Whether one of the links carries the item.
fn has_link(graph: &Graph, links: &[LinkId], item: ItemQualityPair) -> bool {
    links.iter().any(|&link| graph[link].item() == item)
}

/// The flows of every item (or every fluid, with `fluids`), unsorted.
pub fn item_flows(graph: &Graph, data: &DataCache, fluids: bool) -> HashMap<ItemQualityPair, ItemFlow> {
    let mut flows: HashMap<ItemQualityPair, ItemFlow> = HashMap::new();
    let wanted = |item: &ItemQualityPair| data[item.item].is_fluid() == fluids;

    for node in graph.nodes() {
        let id = node.id();
        match node.kind() {
            NodeKind::Recipe(_) => {
                for &input in node.inputs() {
                    if !wanted(&input) {
                        continue;
                    }
                    let flow = flows.entry(input).or_default();
                    let consume = graph.consume_rate(id, input).unwrap_or(0.0);
                    if consume > 0.0 {
                        if has_link(graph, node.input_links(), input) {
                            flow.consumption += consume;
                        } else {
                            flow.input_unlinked += consume;
                        }
                    }
                }
                for &output in node.outputs() {
                    if !wanted(&output) {
                        continue;
                    }
                    let flow = flows.entry(output).or_default();
                    let supply = graph.supply_rate(id, output).unwrap_or(0.0);
                    let overproduced = graph.is_item_overproducing(id, output);
                    let used = if overproduced {
                        graph.supply_used_rate(id, output)
                    } else {
                        supply
                    };
                    if supply > 0.0 {
                        if !has_link(graph, node.output_links(), output) {
                            flow.output_unlinked += supply;
                        }
                        flow.production += supply;
                        if overproduced {
                            flow.output_overflow += supply - used;
                        }
                    }
                }
            }
            NodeKind::Supplier(supplied) if wanted(&supplied.item()) => {
                flows.entry(supplied.item()).or_default().input += graph.actual_rate(id);
            }
            NodeKind::Consumer(consumed) if wanted(&consumed.item()) => {
                flows.entry(consumed.item()).or_default().output += graph.actual_rate(id);
            }
            _ => {}
        }
    }
    flows
}

pub(super) fn item_table(graph: &Graph, data: &DataCache, fluids: bool) -> Table {
    let flows = item_flows(graph, data, fluids);
    let mut pairs: Vec<_> = flows.keys().copied().collect();
    pairs.sort_by(|a, b| compare_items(data, a, b));

    let rate = |value: f64| Cell::rate(value, double_to_string);
    let mut rows = Vec::new();
    for pair in pairs {
        let flow = flows[&pair];
        rows.push(Row {
            key: row_key(data[pair.item].name(), data[pair.quality].name()),
            icon: RowIcon::Item(pair),
            available: data[pair.item].available,
            cells: vec![
                Cell::text(pair.friendly_name(data)),
                rate(flow.input),
                rate(flow.input_unlinked),
                rate(flow.output),
                rate(flow.output_unlinked),
                rate(flow.output_overflow),
                rate(flow.production),
                rate(flow.consumption),
            ],
            flow: Some(flow),
            node: None,
        });
    }
    let kind = if fluids { TableKind::Fluids } else { TableKind::Items };
    Table::new(kind, rows)
}

/// By item name, quality level and quality name.
fn compare_items(data: &DataCache, a: &ItemQualityPair, b: &ItemQualityPair) -> Ordering {
    let by_name = data[a.item].friendly_name().cmp(data[b.item].friendly_name());
    let by_level = data[a.quality].level.cmp(&data[b.quality].level);
    let by_quality = data[a.quality].friendly_name().cmp(data[b.quality].friendly_name());
    by_name.then(by_level).then(by_quality)
}
