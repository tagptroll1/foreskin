//! The rows and tables of the summary window: sorting, filtering and the text export of
//! `GraphSummaryForm` (its `ListViewItem`s become [`Row`]s of [`Cell`]s).

use std::cmp::Ordering;

use crate::nodes::NodeId;
use crate::quality::{AssemblerQualityPair, BeaconQualityPair, ItemQualityPair, RecipeQualityPair};

/// The text of a list view cell; the sub item `Tag` of a number column is `value`.
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub text: String,
    pub value: Option<f64>,
}

impl Cell {
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            value: None,
        }
    }

    pub fn number(text: impl Into<String>, value: f64) -> Self {
        Self {
            text: text.into(),
            value: Some(value),
        }
    }

    /// A rate column: `-` for zero.
    pub fn rate(value: f64, text: impl FnOnce(f64) -> String) -> Self {
        if value == 0.0 {
            return Self::number("-", value);
        }
        Self::number(text(value), value)
    }
}

/// What a row draws as its icon; `Unknown` is the placeholder of `DataCache.UnknownIcon`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowIcon {
    Unknown,
    Item(ItemQualityPair),
    Assembler(AssemblerQualityPair),
    Beacon(BeaconQualityPair),
    Recipe(RecipeQualityPair),
}

/// What flows through one item (the `ItemCounter` of the form), in the graph's rate unit.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ItemFlow {
    pub input: f64,
    pub input_unlinked: f64,
    pub output: f64,
    pub output_unlinked: f64,
    pub output_overflow: f64,
    pub production: f64,
    pub consumption: f64,
}

impl ItemFlow {
    /// Produced by recipe nodes minus consumed through links.
    pub fn net(&self) -> f64 {
        self.production - self.consumption
    }
}

/// The kinds of key node the form lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeClass {
    Supplier,
    Consumer,
    Passthrough,
    Recipe,
    Spoil,
    Plant,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// `name:quality` (C# `ListViewItem.Name`), the last tie break of sorting.
    pub key: String,
    pub icon: RowIcon,
    /// Unavailable objects are listed on a pink background.
    pub available: bool,
    pub cells: Vec<Cell>,
    /// Item rows only.
    pub flow: Option<ItemFlow>,
    /// Key node rows only.
    pub node: Option<(NodeId, NodeClass)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableKind {
    Assemblers,
    Miners,
    Power,
    Beacons,
    Items,
    Fluids,
    KeyNodes,
}

impl TableKind {
    pub fn headers(self) -> &'static [&'static str] {
        match self {
            Self::Assemblers => &["#", "Name", "Power (Assembler)", "Power (Beacons)"],
            Self::Miners => &["#", "Name", "Power (Extractor)", "Power (Beacons)"],
            Self::Power => &["#", "Name", "Power Generated", "Power Consumed"],
            Self::Beacons => &["#", "Name", "Power (Beacon)"],
            Self::Items => &[
                "Item",
                "In",
                "In (x link)",
                "Out",
                "Out (x link)",
                "Overprod.",
                "Produced",
                "Consumed",
            ],
            Self::Fluids => &[
                "Fluid",
                "In",
                "In (x link)",
                "Out",
                "Out (x link)",
                "Overprod.",
                "Produced",
                "Consumed",
            ],
            Self::KeyNodes => &["Node Type", "Node Details", "Node Title", "Throughput", "Factories"],
        }
    }

    /// Column widths of the C# list views.
    pub fn widths(self) -> &'static [f32] {
        match self {
            Self::Assemblers | Self::Miners | Self::Power => &[100.0, 250.0, 100.0, 100.0],
            Self::Beacons => &[100.0, 250.0, 100.0],
            Self::Items | Self::Fluids => &[150.0, 75.0, 75.0, 75.0, 75.0, 75.0, 75.0, 75.0],
            Self::KeyNodes => &[100.0, 200.0, 200.0, 80.0, 80.0],
        }
    }

    /// The column titles of the CSV export.
    pub fn export_headers(self, rate_name: &str) -> Vec<String> {
        let per = format!("(per {rate_name})");
        match self {
            Self::Assemblers => vec![
                "#".into(),
                "Assembler".into(),
                "Electrical power consumed by assemblers (in W)".into(),
                "Electrical power consumed by beacons (in W)".into(),
            ],
            Self::Miners => vec![
                "#".into(),
                "Miner".into(),
                "Electrical power consumed by assemblers (in W)".into(),
                "Electrical power consumed by beacons (in W)".into(),
            ],
            Self::Power => vec![
                "#".into(),
                "Power Building".into(),
                "Electrical power generated (in W)".into(),
                "Electrical power consumed (in W)".into(),
            ],
            Self::Beacons => vec![
                "#".into(),
                "Beacon".into(),
                "Electrical power consumed by beacons (in W)".into(),
            ],
            Self::Items | Self::Fluids => vec![
                self.headers()[0].to_string(),
                format!("Input {per}"),
                format!("Input through un-linked recipe ingredients {per}"),
                format!("Output {per}"),
                format!("Output through un-linked recipe products {per}"),
                format!("Output through overproduction {per}"),
                format!("Produced by recipe nodes {per}"),
                format!("Consumed by recipe nodes {per}"),
            ],
            Self::KeyNodes => vec![
                "Node Type".into(),
                "Node Details (item / recipe name)".into(),
                "Node Title".into(),
                format!("Throughput (for non-recipe nodes) {per}"),
                "Building Count (for recipe nodes)".into(),
            ],
        }
    }

    /// `lastSortOrder` at the start: the column (1 based) the rows are built in order of.
    fn initial_sort(self) -> i32 {
        match self {
            Self::Assemblers | Self::Miners | Self::Power | Self::Beacons => 2,
            Self::Items | Self::Fluids | Self::KeyNodes => 1,
        }
    }
}

/// `name:quality`, C#'s `ListViewItem.Name`.
pub(super) fn row_key(object: &str, quality: &str) -> String {
    format!("{object}:{quality}")
}

/// What the Items/Fluids tab filters on; every box starts checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemFilter {
    pub text: String,
    pub input: bool,
    pub input_unlinked: bool,
    pub output: bool,
    pub output_unlinked: bool,
    pub output_overproduced: bool,
    pub production: bool,
    pub consumption: bool,
}

impl Default for ItemFilter {
    fn default() -> Self {
        Self {
            text: String::new(),
            input: true,
            input_unlinked: true,
            output: true,
            output_unlinked: true,
            output_overproduced: true,
            production: true,
            consumption: true,
        }
    }
}

/// What the Key Nodes tab filters on; every box starts checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyNodeFilter {
    pub text: String,
    pub suppliers: bool,
    pub consumers: bool,
    pub passthrough: bool,
    pub recipes: bool,
}

impl Default for KeyNodeFilter {
    fn default() -> Self {
        Self {
            text: String::new(),
            suppliers: true,
            consumers: true,
            passthrough: true,
            recipes: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Table {
    kind: TableKind,
    rows: Vec<Row>,
    /// `lastSortOrder`: the column plus one, negative when the last sort was reversed.
    last_sort: i32,
}

impl Table {
    pub fn new(kind: TableKind, rows: Vec<Row>) -> Self {
        Self {
            kind,
            rows,
            last_sort: kind.initial_sort(),
        }
    }

    pub fn kind(&self) -> TableKind {
        self.kind
    }

    /// All rows in the current order.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// The column last sorted on and whether that was in reverse.
    pub fn sorted_by(&self) -> (usize, bool) {
        (self.last_sort.unsigned_abs() as usize - 1, self.last_sort < 0)
    }

    /// A click on a column header: sorts by it, a second click reverses.
    pub fn sort_by_column(&mut self, column: usize) {
        let wanted = column as i32 + 1;
        let reverse = self.last_sort == wanted;
        self.last_sort = if reverse { -wanted } else { wanted };
        let kind = self.kind;
        self.rows.sort_by(|a, b| {
            let order = match kind {
                TableKind::Items | TableKind::Fluids => compare_items(column, a, b),
                TableKind::KeyNodes => compare_key_nodes(column, a, b),
                _ => compare_buildings(column, a, b),
            };
            if reverse { order.reverse() } else { order }
        });
    }

    /// The building lists show the rows that contain the filter text.
    pub fn filter_text(&self, text: &str) -> Vec<&Row> {
        let text = text.to_lowercase();
        let mut shown = Vec::new();
        for row in &self.rows {
            if contains_text(row, &text) {
                shown.push(row);
            }
        }
        shown
    }

    pub fn filter_items(&self, filter: &ItemFilter) -> Vec<&Row> {
        let text = filter.text.to_lowercase();
        let flags = [
            filter.input,
            filter.input_unlinked,
            filter.output,
            filter.output_unlinked,
            filter.output_overproduced,
            filter.production,
            filter.consumption,
        ];
        let mut shown = Vec::new();
        for row in &self.rows {
            if !contains_text(row, &text) {
                continue;
            }
            // Column 0 is the name; the flags follow the columns after it.
            let has_flow = flags
                .iter()
                .zip(row.cells.iter().skip(1))
                .any(|(&on, cell)| on && cell.text != "-");
            if has_flow {
                shown.push(row);
            }
        }
        shown
    }

    /// The text only looks at the type, details and title columns. Spoil and plant nodes are
    /// listed by none of the check boxes, so they are never shown.
    pub fn filter_key_nodes(&self, filter: &KeyNodeFilter) -> Vec<&Row> {
        let text = filter.text.to_lowercase();
        let class_shown = |class: NodeClass| match class {
            NodeClass::Supplier => filter.suppliers,
            NodeClass::Consumer => filter.consumers,
            NodeClass::Passthrough => filter.passthrough,
            NodeClass::Recipe => filter.recipes,
            NodeClass::Spoil | NodeClass::Plant => false,
        };
        let mut shown = Vec::new();
        for row in &self.rows {
            let class_ok = row.node.is_some_and(|(_, class)| class_shown(class));
            if class_ok && contains_text_in(row, &text, 3) {
                shown.push(row);
            }
        }
        shown
    }
}

fn contains_text(row: &Row, lowercase_filter: &str) -> bool {
    contains_text_in(row, lowercase_filter, row.cells.len())
}

/// Whether one of the first `columns` cells contains the (lowercase) filter.
fn contains_text_in(row: &Row, lowercase_filter: &str, columns: usize) -> bool {
    if lowercase_filter.is_empty() {
        return true;
    }
    for cell in row.cells.iter().take(columns) {
        if cell.text.to_lowercase().contains(lowercase_filter) {
            return true;
        }
    }
    false
}

/// `StringComparison.OrdinalIgnoreCase`.
fn cmp_ignore_case(a: &str, b: &str) -> Ordering {
    a.chars()
        .flat_map(char::to_uppercase)
        .cmp(b.chars().flat_map(char::to_uppercase))
}

/// `-a.CompareTo(b)` of the column values: larger first; columns without values tie.
fn cmp_values_descending(column: usize, a: &Row, b: &Row) -> Ordering {
    match (
        a.cells.get(column).and_then(|c| c.value),
        b.cells.get(column).and_then(|c| c.value),
    ) {
        (Some(a), Some(b)) => b.partial_cmp(&a).unwrap_or(Ordering::Equal),
        _ => Ordering::Equal,
    }
}

fn text_of(row: &Row, column: usize) -> &str {
    row.cells.get(column).map_or("", |c| c.text.as_str())
}

fn compare_buildings(column: usize, a: &Row, b: &Row) -> Ordering {
    let primary = if column == 1 {
        cmp_ignore_case(text_of(a, 1), text_of(b, 1))
    } else {
        cmp_values_descending(column, a, b)
    };
    primary
        .then_with(|| cmp_ignore_case(text_of(a, 1), text_of(b, 1)))
        .then_with(|| a.key.cmp(&b.key))
}

fn compare_items(column: usize, a: &Row, b: &Row) -> Ordering {
    let primary = if column == 0 {
        cmp_ignore_case(text_of(a, 0), text_of(b, 0))
    } else {
        cmp_values_descending(column, a, b)
    };
    primary
        .then_with(|| cmp_ignore_case(text_of(a, 0), text_of(b, 0)))
        .then_with(|| a.key.cmp(&b.key))
}

/// Digit runs padded to 20 places, so that `Node 9` comes before `Node 10`.
fn natural_key(text: &str) -> String {
    let mut key = String::new();
    let mut digits = String::new();
    for c in text.to_lowercase().chars() {
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        if !digits.is_empty() {
            key.push_str(&format!("{digits:0>20}"));
            digits.clear();
        }
        key.push(c);
    }
    if !digits.is_empty() {
        key.push_str(&format!("{digits:0>20}"));
    }
    key
}

fn compare_natural(a: &str, b: &str) -> Ordering {
    natural_key(a).cmp(&natural_key(b))
}

fn compare_key_nodes(column: usize, a: &Row, b: &Row) -> Ordering {
    let mut result = match column {
        2 => compare_natural(text_of(a, 2), text_of(b, 2)),
        0 | 1 => cmp_ignore_case(text_of(a, column), text_of(b, column)),
        _ => cmp_values_descending(column, a, b),
    };
    if result == Ordering::Equal && column != 2 {
        result = compare_natural(text_of(a, 2), text_of(b, 2));
    }
    if result == Ordering::Equal && column != 0 {
        result = cmp_ignore_case(text_of(a, 0), text_of(b, 0));
    }
    if result == Ordering::Equal && column != 1 {
        result = cmp_ignore_case(text_of(a, 1), text_of(b, 1));
    }
    if result == Ordering::Equal {
        result = a.node.map(|n| n.0).cmp(&b.node.map(|n| n.0));
    }
    result
}

/// The CSV text of `ExportCSV`: each section is its header line and its rows, commas dropped
/// from the cells, with an empty line between sections.
pub fn export_text(sections: &[(TableKind, Vec<&Row>)], rate_name: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for (kind, rows) in sections {
        let headers = kind.export_headers(rate_name);
        lines.push(headers.join(","));
        for row in rows {
            let cells: Vec<String> = (0..headers.len())
                .map(|column| {
                    text_of(row, column)
                        .replace(',', "")
                        .replace('\n', "; ")
                        .replace('\t', "")
                })
                .collect();
            lines.push(cells.join(","));
        }
        lines.push(String::new());
    }
    lines.pop();
    lines.iter().map(|line| format!("{line}\n")).collect()
}
