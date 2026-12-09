//! Aggregation on small built graphs and on the `Flowchart.fjson` fixture.

use std::path::PathBuf;
use std::sync::Arc;

use foreskin_data::load::{LoadOptions, Preset, load_preset};

use super::*;
use crate::save::read_viewer;
use crate::session::{Session, building_count_text};
use crate::test_util::{BuiltData, GraphBuilder, NodeSpec, simple_chain};

fn first_column(rows: Vec<&Row>) -> Vec<String> {
    rows.iter().map(|r| r.cells[0].text.clone()).collect()
}

/// The first cells of the item rows a filter leaves.
fn item_names(summary: &Summary, filter: &ItemFilter) -> Vec<String> {
    first_column(summary.items.filter_items(filter))
}

fn key_names(summary: &Summary, filter: &KeyNodeFilter) -> Vec<String> {
    first_column(summary.key_nodes.filter_key_nodes(filter))
}

/// The sum of the `#` column.
fn count(table: &Table) -> f64 {
    let mut sum = 0.0;
    for row in table.rows() {
        sum += row.cells[0].value.unwrap_or(0.0);
    }
    sum
}

/// The texts of the row whose first or second cell is `name`.
fn cells(table: &Table, name: &str) -> Vec<String> {
    for row in table.rows() {
        if row.cells[0].text == name || row.cells[1].text == name {
            return row.cells.iter().map(|c| c.text.clone()).collect();
        }
    }
    panic!("no row {name}");
}

fn flow(table: &Table, name: &str) -> ItemFlow {
    for row in table.rows() {
        if row.cells[0].text == name {
            return row.flow.expect("item rows have a flow");
        }
    }
    panic!("no row {name}");
}

fn solved_chain() -> BuiltData {
    let (builder, _) = simple_chain();
    let mut built = builder.build();
    assert!(built.graph.optimize(&built.ctx.data).is_empty());
    built
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * a.abs().max(b.abs()).max(1.0)
}

#[test]
fn energy_and_count_texts() {
    assert_eq!(double_to_energy(0.0, "W"), "0 W");
    assert_eq!(double_to_energy(20.0, "W"), "20 W");
    assert_eq!(double_to_energy(1500.0, "W"), "1.5 KW");
    assert_eq!(double_to_energy(2.5e6, "W"), "2.5 MW");
    assert_eq!(double_to_energy(-3e9, "W"), "-3 GW");
    assert_eq!(double_to_energy(1.234e12, "J"), "1.23 PJ");
    assert_eq!(building_count_text(12), "12");
    assert_eq!(building_count_text(1_234_567), "1,234,567");
    assert_eq!(building_count_text(10_000_000), "1e7");
    assert_eq!(building_count_text(12_345_678), "1.23e7");
}

#[test]
fn chain_items_are_listed_with_their_flows() {
    let built = solved_chain();
    let summary = summarize(&built.graph, &built.ctx.data);

    assert_eq!(summary.rate_name, "1 sec");
    assert_eq!(summary.items_tab_title(), "Items/Fluids ( per 1 sec)");
    assert!(summary.fluids.rows().is_empty());
    assert_eq!(item_names(&summary, &ItemFilter::default()), ["Ore", "Plate"]);

    // Columns: In, In (x link), Out, Out (x link), Overprod., Produced, Consumed.
    let ore = ["Ore", "10", "-", "-", "-", "-", "-", "10"];
    assert_eq!(cells(&summary.items, "Ore"), ore);
    let plate = ["Plate", "-", "-", "10", "-", "-", "10", "-"];
    assert_eq!(cells(&summary.items, "Plate"), plate);
    assert!(close(flow(&summary.items, "Plate").net(), 10.0));
    assert!(close(flow(&summary.items, "Ore").net(), -10.0));
}

#[test]
fn chain_buildings_and_totals() {
    let built = solved_chain();
    let summary = summarize(&built.graph, &built.ctx.data);

    assert_eq!(summary.assemblers.rows().len(), 1);
    assert!(summary.miners.rows().is_empty());
    assert!(summary.power.rows().is_empty());
    assert!(summary.beacons.rows().is_empty());
    let assembler = &summary.assemblers.rows()[0];
    assert!(assembler.available);
    assert_eq!(count(&summary.assemblers), summary.building_total);
    assert!(assembler.cells[0].value.is_some());
    let total = double_to_string(summary.building_total);
    assert_eq!(summary.building_count_label(), format!("#Buildings: {total}"));
    assert_eq!(summary.beacon_count_label(), "#Beacons: 0");
    // Nothing produces power, so there is no net line.
    assert_eq!(summary.power_net_label(), None);
    assert!(summary.power_consumption_label().starts_with("Power Consumption: "));
}

#[test]
fn unlinked_and_overproduced_flows() {
    let mut builder = GraphBuilder::new();
    let spec = NodeSpec::recipe(Some("alone")).input("Ore", 1.0).output("Plate", 1.0);
    let recipe = builder.add(spec.target(2.0));
    let mut built = builder.build();
    assert!(built.graph.optimize(&built.ctx.data).is_empty());
    let rate = built.graph.actual_rate(built.node(recipe));
    assert!(rate > 0.0);

    let summary = summarize(&built.graph, &built.ctx.data);
    let ore = flow(&summary.items, "Ore");
    assert_eq!(ore.input, 0.0);
    assert_eq!(ore.consumption, 0.0);
    assert!(close(ore.input_unlinked, rate));
    let plate = flow(&summary.items, "Plate");
    assert!(close(plate.production, rate));
    assert!(close(plate.output_unlinked, rate));
    assert!(close(plate.output_overflow, rate));
    assert!(close(plate.net(), rate));
}

#[test]
fn item_filters_and_sorting() {
    let built = solved_chain();
    let mut summary = summarize(&built.graph, &built.ctx.data);
    let all = ItemFilter::default();

    assert_eq!(item_names(&summary, &all), ["Ore", "Plate"]);
    let only_consumed = ItemFilter {
        input: false,
        input_unlinked: false,
        output: false,
        output_unlinked: false,
        output_overproduced: false,
        production: false,
        ..ItemFilter::default()
    };
    assert_eq!(item_names(&summary, &only_consumed), ["Ore"]);
    let by_text = ItemFilter {
        text: "PLA".into(),
        ..ItemFilter::default()
    };
    assert_eq!(item_names(&summary, &by_text), ["Plate"]);
    // The text is also matched against the numbers.
    let by_number = ItemFilter {
        text: "10".into(),
        ..ItemFilter::default()
    };
    assert_eq!(item_names(&summary, &by_number), ["Ore", "Plate"]);
    let none = ItemFilter {
        consumption: false,
        ..only_consumed
    };
    assert!(item_names(&summary, &none).is_empty());

    // The rows start in name order, so a first click on the name column reverses them.
    assert_eq!(summary.items.sorted_by(), (0, false));
    summary.items.sort_by_column(0);
    assert_eq!(item_names(&summary, &all), ["Plate", "Ore"]);
    summary.items.sort_by_column(0);
    assert_eq!(item_names(&summary, &all), ["Ore", "Plate"]);
    // Number columns put the larger value first.
    summary.items.sort_by_column(6);
    assert_eq!(item_names(&summary, &all), ["Plate", "Ore"]);
    assert_eq!(summary.items.sorted_by(), (6, false));
}

#[test]
fn key_nodes_are_listed_filtered_and_sorted() {
    let (builder, [ore, recipe, plate]) = simple_chain();
    let mut built = builder.build();
    for (handle, title) in [(ore, "Node 10"), (recipe, "Node 9"), (plate, "Node 9")] {
        let id = built.node(handle);
        let node = built.graph.node_mut(id).expect("node");
        node.set_key_node(true);
        node.set_key_node_title(title);
    }
    assert!(built.graph.optimize(&built.ctx.data).is_empty());
    let mut summary = summarize(&built.graph, &built.ctx.data);

    assert_eq!(summary.key_nodes.rows().len(), 3);
    let recipe_row = cells(&summary.key_nodes, "chain");
    assert_eq!(recipe_row[0], "Recipe");
    assert_eq!(recipe_row[2], "Node 9");
    assert_eq!(recipe_row[3], "-");
    let sets = built.graph.actual_set_value(&built.ctx.data, built.node(recipe));
    assert_eq!(recipe_row[4], double_to_string(sets));
    let supplier_row = cells(&summary.key_nodes, "Ore");
    assert_eq!(supplier_row, ["Supplier", "Ore", "Node 10", "10", "-"]);

    let all = KeyNodeFilter::default();
    let only_recipes = KeyNodeFilter {
        suppliers: false,
        consumers: false,
        passthrough: false,
        ..KeyNodeFilter::default()
    };
    assert_eq!(key_names(&summary, &only_recipes), ["Recipe"]);
    let by_title = KeyNodeFilter {
        text: "node 10".into(),
        ..KeyNodeFilter::default()
    };
    assert_eq!(key_names(&summary, &by_title), ["Supplier"]);

    // Titles sort naturally (`Node 9` before `Node 10`); ties fall back to the other columns.
    summary.key_nodes.sort_by_column(2);
    assert_eq!(key_names(&summary, &all), ["Consumer", "Recipe", "Supplier"]);
    summary.key_nodes.sort_by_column(2);
    assert_eq!(key_names(&summary, &all), ["Supplier", "Recipe", "Consumer"]);
}

#[test]
fn text_export_follows_the_csv_layout() {
    let built = solved_chain();
    let summary = summarize(&built.graph, &built.ctx.data);

    let text = summary.items_text(&ItemFilter::default());
    let lines: Vec<&str> = text.lines().collect();
    let per = "(per 1 sec)";
    let header = [
        "Item".to_string(),
        format!("Input {per}"),
        format!("Input through un-linked recipe ingredients {per}"),
        format!("Output {per}"),
        format!("Output through un-linked recipe products {per}"),
        format!("Output through overproduction {per}"),
        format!("Produced by recipe nodes {per}"),
        format!("Consumed by recipe nodes {per}"),
    ];
    assert_eq!(lines[0], header.join(","));
    assert_eq!(lines[1], "Ore,10,-,-,-,-,-,10");
    assert_eq!(lines[2], "Plate,-,-,10,-,-,10,-");
    // A blank line between the sections, none at the end.
    assert_eq!(lines[3], "");
    assert!(lines[4].starts_with("Fluid,Input (per 1 sec)"));
    assert_eq!(lines.len(), 5);

    let buildings = summary.buildings_text("");
    assert!(buildings.starts_with("#,Assembler,Electrical power consumed by assemblers (in W),"));
    assert!(buildings.contains("\n\n#,Miner,"));
    assert!(buildings.ends_with("consumed by beacons (in W)\n"));
    // A filter without matches leaves the headers only.
    let filtered = summary.buildings_text("no such building");
    assert!(!filtered.contains("§§test"));
}

fn fixture_session() -> Session {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let preset = Preset::new("Factorio 2.0 Space Age", root.join("assets/presets"));
    let options = LoadOptions {
        load_icons: false,
        filter_recipes: true,
    };
    let data = load_preset(&preset, options, |_, _| {}).expect("bundled preset loads");
    let json = std::fs::read_to_string(root.join("tests/fixtures/Flowchart.fjson")).expect("fixture");
    let document = read_viewer(&json).expect("a viewer save");
    let mut session = Session::new(Graph::new(), Arc::new(data));
    session.open(&document).expect("loads");
    session
}

/// Sums the rates of the nodes without going through the summary.
#[derive(Default)]
struct Independent {
    produced: f64,
    consumed_linked: f64,
    consumed_unlinked: f64,
    supplied: f64,
    taken: f64,
}

fn sum_nodes(graph: &Graph) -> Independent {
    let mut sums = Independent::default();
    for node in graph.nodes() {
        let id = node.id();
        match node.kind() {
            NodeKind::Recipe(_) => {
                for &output in node.outputs() {
                    sums.produced += graph.supply_rate(id, output).unwrap_or(0.0).max(0.0);
                }
                for &input in node.inputs() {
                    let rate = graph.consume_rate(id, input).unwrap_or(0.0).max(0.0);
                    if node.input_links().iter().any(|&l| graph[l].item() == input) {
                        sums.consumed_linked += rate;
                    } else {
                        sums.consumed_unlinked += rate;
                    }
                }
            }
            NodeKind::Supplier(_) => sums.supplied += graph.actual_rate(id),
            NodeKind::Consumer(_) => sums.taken += graph.actual_rate(id),
            _ => {}
        }
    }
    sums
}

#[test]
fn flowchart_flows_match_the_nodes() {
    let session = fixture_session();
    let (graph, data) = (session.graph(), session.data());
    let sums = sum_nodes(graph);

    let mut flows = Vec::new();
    for fluids in [false, true] {
        flows.extend(item_flows(graph, data, fluids).into_values());
    }
    let total = |f: fn(&ItemFlow) -> f64| flows.iter().map(f).sum::<f64>();
    assert!(sums.produced > 0.0);
    assert!(close(total(|f| f.production), sums.produced));
    assert!(close(total(|f| f.consumption), sums.consumed_linked));
    assert!(close(total(|f| f.input_unlinked), sums.consumed_unlinked));
    assert!(close(total(|f| f.input), sums.supplied));
    assert!(close(total(|f| f.output), sums.taken));
    // Produced minus consumed is the net of every item, and of all of them together.
    let net = sums.produced - sums.consumed_linked;
    assert!(close(total(ItemFlow::net), net));
}

#[test]
fn flowchart_tables_show_the_flows() {
    let session = fixture_session();
    let (graph, data) = (session.graph(), session.data());
    let summary = summarize(graph, data);

    let listed = summary.items.rows().len() + summary.fluids.rows().len();
    assert!(summary.items.rows().len() > 1);
    let item_count = item_flows(graph, data, false).len();
    let fluid_count = item_flows(graph, data, true).len();
    assert_eq!(listed, item_count + fluid_count);
    for table in [&summary.items, &summary.fluids] {
        for row in table.rows() {
            let flow = row.flow.expect("item rows have a flow");
            let values = [
                flow.input,
                flow.input_unlinked,
                flow.output,
                flow.output_unlinked,
                flow.output_overflow,
                flow.production,
                flow.consumption,
            ];
            for (cell, value) in row.cells[1..].iter().zip(values) {
                let text = if value == 0.0 {
                    "-".to_string()
                } else {
                    double_to_string(value)
                };
                assert_eq!(cell.text, text, "{}", row.key);
                assert_eq!(cell.value, Some(value));
            }
            assert!(close(flow.net(), flow.production - flow.consumption));
        }
    }

    // Buildings: the lists add up to the totals.
    let listed = count(&summary.assemblers) + count(&summary.miners) + count(&summary.power);
    assert!(listed > 0.0);
    assert!(listed <= summary.building_total);
    assert_eq!(count(&summary.beacons), summary.beacon_total);
    let key_nodes = graph.nodes().filter(|n| n.is_key_node()).count();
    assert_eq!(summary.key_nodes.rows().len(), key_nodes);

    // Sorting keeps every row.
    let mut items = summary.items.clone();
    let rows = items.rows().len();
    for column in 0..8 {
        items.sort_by_column(column);
        assert_eq!(items.rows().len(), rows);
    }
}
