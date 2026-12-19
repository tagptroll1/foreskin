//! What the canvas draws (`NodeViewModels.cs`, `NodeLinkViewModel.cs`, and the texts, tabs,
//! sizes and color states of the node elements). Snapshots: take them again after a change.

use foreskin_data::model::{DataObject, EntityKind, ItemId};

use super::format::{building_quantity_to_text, double_to_string, optional_decimals, signed_percent};
use super::per_machine::per_machine_rate;
use super::{Fix, Session};
use crate::graph::RecipeTotals;
use crate::links::{LinkId, LinkType};
use crate::nodes::{CarrierKind, Node, NodeDirection, NodeId, NodeKind, NodeState, Point, RateType, RecipeNode};
use crate::quality::{AssemblerQualityPair, BeaconQualityPair, ItemQualityPair, ModuleQualityPair, RecipeQualityPair};

const SIMPLE_HEIGHT: i32 = 96;
const RECIPE_HEIGHT: i32 = 144;
const TAB_PADDING: i32 = 7;
const TAB_WIDTH: i32 = 41;
const WIDTH_STEP: i32 = 24;
const MIN_WIDTH: i32 = WIDTH_STEP * 6;
const PASSTHROUGH_WIDTH: i32 = WIDTH_STEP * 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

const CORAL: Rgb = Rgb(255, 127, 80);

/// The color of a node's border: whether its flow matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowState {
    Equal,
    Overproducing,
    Undersupplied,
}

impl FlowState {
    pub fn color(self) -> Rgb {
        match self {
            Self::Equal => Rgb(0, 100, 0),
            Self::Overproducing => Rgb(184, 134, 11),
            Self::Undersupplied => Rgb(139, 0, 0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabBorder {
    Regular,
    Overproduced,
    Disconnected,
}

impl TabBorder {
    pub fn color(self) -> Rgb {
        match self {
            Self::Regular => Rgb(105, 105, 105),
            Self::Overproduced => FlowState::Overproducing.color(),
            Self::Disconnected => FlowState::Undersupplied.color(),
        }
    }
}

/// An item input or output of a node.
#[derive(Debug, Clone, PartialEq)]
pub struct TabView {
    pub item: ItemQualityPair,
    pub side: LinkType,
    /// Consumed (inputs) or produced (outputs), in the graph's rate unit.
    pub rate: f64,
    /// What the links take of an output; 0 for inputs.
    pub used_rate: f64,
    pub overproducing: bool,
    pub links: Vec<LinkId>,
    pub border: TabBorder,
    /// The rate; for an overproducing output the used rate on a line above it.
    pub text: String,
    /// The belt / inserter item names chosen for this tab. Only those the loaded preset has, and
    /// none for fluids; the app tells which of them it knows.
    pub belt_override: Option<String>,
    pub inserter_override: Option<String>,
    /// What one machine of the node moves through this tab at full speed, in the graph's rate
    /// unit. None for nodes without buildings, plants, and the output of drills.
    pub per_machine_rate: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeIcon {
    None,
    Item(ItemQualityPair),
    Recipe(RecipeQualityPair),
    Spoilage,
    Planting,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeaconView {
    pub beacon: BeaconQualityPair,
    pub modules: Vec<ModuleQualityPair>,
    pub count: f64,
    pub per_assembler: f64,
    pub constant: f64,
    /// Watts per beacon.
    pub energy_consumption: f64,
    /// `x 8`, drawn at medium detail.
    pub count_text: String,
    /// `x 8 Σ16`, drawn at high detail.
    pub total_text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecipeView {
    pub recipe: RecipeQualityPair,
    pub assembler: AssemblerQualityPair,
    pub fuel: Option<ItemId>,
    pub fuel_remains: Option<ItemId>,
    pub assembler_modules: Vec<ModuleQualityPair>,
    pub beacon: Option<BeaconView>,
    pub neighbour_count: f64,
    pub extra_productivity: f64,
    pub low_priority: bool,
    pub max_quality_steps: u32,
    pub consumption_multiplier: f64,
    pub speed_multiplier: f64,
    pub productivity_multiplier: f64,
    pub pollution_multiplier: f64,
    pub quality_multiplier: f64,
    pub assembler_speed: f64,
    /// Watts per assembler.
    pub assembler_energy_consumption: f64,
    pub assembler_pollution_production: f64,
    pub generator_minimum_temperature: Option<f64>,
    pub generator_maximum_temperature: Option<f64>,
    pub generator_effectivity: Option<f64>,
    /// Watts per generator.
    pub generator_electrical_production: f64,
    pub totals: RecipeTotals,
    /// `x2.5` next to the assembler icon.
    pub assembler_count_text: String,
    /// The label and value columns beside the assembler at high detail; empty if none.
    pub info_labels: String,
    pub info_values: String,
    /// Productivity markers drawn at low detail (at most 6 are shown, more get a plus).
    pub productivity_ticks: usize,
    /// The first marker stands for the extra productivity bonus.
    pub has_extra_productivity: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum NodeViewKind {
    Supplier(ItemQualityPair),
    Consumer(ItemQualityPair),
    Passthrough {
        item: ItemQualityPair,
        simple_draw: bool,
        /// Drawn as a plain line: simple-draw is on and there is nothing to show.
        draw_as_line: bool,
    },
    Recipe(Box<RecipeView>),
    Spoil {
        input: ItemQualityPair,
        output: ItemQualityPair,
    },
    Plant {
        seed: ItemQualityPair,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodeView {
    pub id: NodeId,
    pub kind: NodeViewKind,
    pub location: Point,
    pub direction: NodeDirection,
    pub key_node: bool,
    pub key_node_title: String,
    pub completed: bool,
    pub rate_type: RateType,
    pub state: NodeState,
    pub width: i32,
    /// Recipe nodes shrink to 96 at low detail.
    pub height: i32,
    pub icon: NodeIcon,
    /// The bold heading of supplier, consumer and limited passthrough nodes.
    pub title: Option<&'static str>,
    /// The body text: a name, a limit or a slot or tile count.
    pub text: String,
    /// The body text at low detail.
    pub low_detail_text: String,
    /// Shown while the pointer is over the node.
    pub help: String,
    pub background: Rgb,
    pub flow: FlowState,
    /// Inputs and outputs in drawing order, left to right.
    pub inputs: Vec<TabView>,
    pub outputs: Vec<TabView>,
    pub actual_rate: f64,
    pub desired_rate: f64,
    pub actual_set_value: f64,
    pub desired_set_value: f64,
    pub max_desired_set_value: f64,
    pub set_value_description: String,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub error_fixes: Vec<Fix>,
    pub warning_fixes: Vec<Fix>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinkView {
    pub id: LinkId,
    pub supplier: NodeId,
    pub consumer: NodeId,
    pub item: ItemQualityPair,
    /// In the graph's rate unit.
    pub throughput: f64,
    pub supplier_direction: NodeDirection,
    pub consumer_direction: NodeDirection,
    pub valid: bool,
}

/// Width for the tabs of a recipe or plant node.
fn width_for(tabs: usize) -> i32 {
    let tabs = i32::try_from(tabs).unwrap_or(0);
    let width = MIN_WIDTH.max(TAB_PADDING + tabs * (TAB_WIDTH + TAB_PADDING) + 10);
    (width + WIDTH_STEP - 1) / WIDTH_STEP * WIDTH_STEP
}

impl Session {
    pub fn link_view(&self, id: LinkId) -> Option<LinkView> {
        let link = self.graph.link(id)?;
        Some(LinkView {
            id,
            supplier: link.supplier(),
            consumer: link.consumer(),
            item: link.item(),
            throughput: self.graph.link_throughput(id),
            supplier_direction: self.graph[link.supplier()].direction,
            consumer_direction: self.graph[link.consumer()].direction,
            valid: link.is_valid(),
        })
    }

    pub fn link_views(&self) -> Vec<LinkView> {
        self.graph.links().filter_map(|l| self.link_view(l.id())).collect()
    }

    /// Every node, oldest first. `round_assemblers` is the "round assembler count" setting.
    pub fn node_views(&self, round_assemblers: bool) -> Vec<NodeView> {
        self.graph
            .nodes()
            .filter_map(|n| self.node_view(n.id(), round_assemblers))
            .collect()
    }

    pub fn node_view(&self, id: NodeId, round_assemblers: bool) -> Option<NodeView> {
        let node = self.graph.node(id)?;
        let data = self.data();
        let graph = &self.graph;
        let name = |pair: ItemQualityPair| pair.friendly_name(data);
        let actual_set_value = graph.actual_set_value(data, id);
        let overproducing = graph.is_overproducing(id);
        let manual_not_met = graph.manual_rate_not_met(data, id);
        let inputs = self.tabs(node, LinkType::Input);
        let outputs = self.tabs(node, LinkType::Output);

        let mut title = None;
        let mut text = String::new();
        let mut low_detail_text = None;
        let mut width = MIN_WIDTH;
        let mut height = SIMPLE_HEIGHT;
        let (kind, icon, background, help) = match node.kind() {
            NodeKind::Supplier(item_node) => {
                let item = item_node.item();
                title = Some(match node.rate_type() {
                    RateType::Auto => "Infinite Source:",
                    RateType::Manual => "Exact Input:",
                });
                text = name(item);
                let help =
                    format!("Left click on this node to edit quantity of {text} produced.\nRight click for options.");
                (
                    NodeViewKind::Supplier(item),
                    NodeIcon::Item(item),
                    Rgb(231, 214, 224),
                    help,
                )
            }
            NodeKind::Consumer(item_node) => {
                let item = item_node.item();
                title = Some(match node.rate_type() {
                    RateType::Auto => "Infinite Sink:",
                    RateType::Manual => "Required Output:",
                });
                text = name(item);
                let help =
                    format!("Left click on this node to edit quantity of {text} required.\nRight click for options.");
                (
                    NodeViewKind::Consumer(item),
                    NodeIcon::Item(item),
                    Rgb(249, 237, 195),
                    help,
                )
            }
            NodeKind::Passthrough(passthrough) => {
                let item = passthrough.item();
                width = PASSTHROUGH_WIDTH;
                if node.rate_type() == RateType::Manual {
                    title = Some("-Limit-");
                    text = double_to_string(graph.desired_rate(data, id));
                }
                let draw_as_line = passthrough.simple_draw()
                    && node.rate_type() == RateType::Auto
                    && !node.is_key_node()
                    && !overproducing
                    && !manual_not_met
                    && !node.input_links().is_empty()
                    && !node.output_links().is_empty();
                let help = format!(
                    "Left click on this node to edit the throughput of {}.\nRight click for options.",
                    name(item)
                );
                let kind = NodeViewKind::Passthrough {
                    item,
                    simple_draw: passthrough.simple_draw(),
                    draw_as_line,
                };
                (kind, NodeIcon::None, Rgb(200, 200, 200), help)
            }
            NodeKind::Recipe(recipe) => {
                let pair = recipe.recipe();
                width = width_for(inputs.len().max(outputs.len()));
                height = RECIPE_HEIGHT;
                text = pair.friendly_name(data);
                let entity = data[recipe.assembler()].kind.type_name(false).to_lowercase();
                let help = format!(
                    "Left click on this node to edit its {entity}, modules, beacon, etc.\nRight click for options."
                );
                let view = self.recipe_view(id, recipe, round_assemblers)?;
                (
                    NodeViewKind::Recipe(Box::new(view)),
                    NodeIcon::Recipe(pair),
                    Rgb(190, 217, 212),
                    help,
                )
            }
            NodeKind::Spoil(spoil) => {
                let (input, output) = (spoil.input(), spoil.output());
                let count = building_quantity_to_text(actual_set_value, round_assemblers);
                text = format!("{count} stacks");
                low_detail_text = Some(format!("{} Spoilage", name(input)));
                let help = format!(
                    "Left click on this node to edit the throughput of {} Spoilage.\nxN quantity lists number of slots required for throughput.\nRight click for options.",
                    name(input)
                );
                (
                    NodeViewKind::Spoil { input, output },
                    NodeIcon::Spoilage,
                    Rgb(190, 217, 212),
                    help,
                )
            }
            NodeKind::Plant(plant) => {
                let seed = plant.seed();
                width = width_for(outputs.len());
                let count = building_quantity_to_text(actual_set_value, round_assemblers);
                text = format!("{count} tiles");
                low_detail_text = Some(format!("{} Planting", name(seed)));
                let help = format!(
                    "Left click on this node to edit the throughput of {} Growth.\nxN quantity lists number of tiles required for throughput.\nRight click for options.",
                    name(seed)
                );
                (
                    NodeViewKind::Plant { seed },
                    NodeIcon::Planting,
                    Rgb(190, 217, 212),
                    help,
                )
            }
        };

        let flow = if manual_not_met && !matches!(node.kind(), NodeKind::Supplier(_)) {
            FlowState::Undersupplied
        } else if overproducing {
            FlowState::Overproducing
        } else {
            FlowState::Equal
        };
        Some(NodeView {
            id,
            kind,
            location: node.location,
            direction: node.direction,
            key_node: node.is_key_node(),
            key_node_title: node.key_node_title().to_string(),
            completed: node.is_completed(),
            rate_type: node.rate_type(),
            state: node.state(),
            width,
            height,
            icon,
            title,
            low_detail_text: low_detail_text.unwrap_or_else(|| text.clone()),
            text,
            help,
            background: if node.state() == NodeState::Error {
                CORAL
            } else {
                background
            },
            flow,
            inputs,
            outputs,
            actual_rate: graph.actual_rate(id),
            desired_rate: graph.desired_rate(data, id),
            actual_set_value,
            desired_set_value: graph.desired_set_value(data, id),
            max_desired_set_value: graph.max_desired_set_value(id),
            set_value_description: graph.set_value_description(id),
            errors: node.errors(data),
            warnings: node.warnings(data),
            error_fixes: self.error_fixes(id),
            warning_fixes: self.warning_fixes(id),
        })
    }

    /// The tabs of one side, ordered by the direction their links leave in, then by item.
    fn tabs(&self, node: &Node, side: LinkType) -> Vec<TabView> {
        let id = node.id();
        let items = match side {
            LinkType::Input => node.inputs(),
            LinkType::Output => node.outputs(),
        };
        let data = self.data();
        let machines = self.machines_of(node);
        let mut tabs: Vec<TabView> = items
            .iter()
            .map(|&item| {
                let links = self.tab_links(id, side, item);
                let (rate, used_rate, overproducing) = match side {
                    LinkType::Input => (self.graph.consume_rate(id, item).unwrap_or(0.0), 0.0, false),
                    LinkType::Output => (
                        self.graph.supply_rate(id, item).unwrap_or(0.0),
                        self.graph.supply_used_rate(id, item),
                        self.graph.is_item_overproducing(id, item),
                    ),
                };
                let mut text = double_to_string(rate);
                let border = if overproducing {
                    text = format!("{}\n{text}", double_to_string(used_rate));
                    TabBorder::Overproduced
                } else if links.is_empty() {
                    TabBorder::Disconnected
                } else {
                    TabBorder::Regular
                };
                let chosen = node
                    .carrier_override(side, item)
                    .filter(|_| !data[item.item].is_fluid());
                let known = |kind| {
                    let name = chosen?.name(kind)?;
                    data.items().contains_key(name).then(|| name.to_string())
                };
                let per_machine_rate = machines
                    .and_then(|(kind, count)| per_machine_rate(kind, side, rate, count))
                    .filter(|_| !data[item.item].is_fluid());
                TabView {
                    per_machine_rate,
                    belt_override: known(CarrierKind::Belt),
                    inserter_override: known(CarrierKind::Inserter),
                    item,
                    side,
                    rate,
                    used_rate,
                    overproducing,
                    links,
                    border,
                    text,
                }
            })
            .collect();
        tabs.sort_by_cached_key(|tab| {
            (
                self.tab_heuristic(tab),
                data[tab.item.item].name().to_string(),
                data[tab.item.quality].level,
                data[tab.item.quality].name().to_string(),
            )
        });
        tabs
    }

    fn tab_heuristic(&self, tab: &TabView) -> i64 {
        tab.links
            .iter()
            .map(|&l| {
                let link = &self.graph[l];
                let supplier = self.graph[link.supplier()].location;
                let consumer = self.graph[link.consumer()].location;
                let x = f64::from(supplier.x) - f64::from(consumer.x);
                let y = f64::from(supplier.y) - f64::from(consumer.y);
                let x = if tab.side == LinkType::Input { x } else { -x };
                let up = if y > 0.0 { 1.0 } else { 0.0 };
                (x.atan2(y) * 1000.0 + up).round_ties_even() as i64
            })
            .sum()
    }

    fn recipe_view(&self, id: NodeId, node: &RecipeNode, round_assemblers: bool) -> Option<RecipeView> {
        let data = self.data();
        let totals = self.graph.recipe_totals(data, id)?;
        let rate_multiplier = self.graph.rate_unit.multiplier();
        let temperature = self.graph.generator_average_temperature(data, id).unwrap_or(0.0);
        let assembler = &data[node.assembler()];

        let beacon = node.beacon().map(|beacon| {
            let count = optional_decimals(node.beacon_count(), 2);
            let total = f64::from(totals.beacons);
            let total = if total >= 10_000.0 {
                building_quantity_to_text(total, false)
            } else {
                optional_decimals(total, 0)
            };
            BeaconView {
                beacon,
                modules: node.beacon_modules().to_vec(),
                count: node.beacon_count(),
                per_assembler: node.beacons_per_assembler(),
                constant: node.beacons_const(),
                energy_consumption: node.beacon_energy_consumption(data),
                count_text: format!("x {count}"),
                total_text: format!("x {count} Σ{total}"),
            }
        });

        let speed = node.speed_multiplier(data, rate_multiplier);
        let productivity = node.productivity_bonus(data) + 1.0;
        let consumption = node.consumption_multiplier(data);
        let quality = node.quality_multiplier(data);
        let effectivity = node.generator_effectivity(data, temperature);

        let (mut info_labels, mut info_values) = (String::new(), String::new());
        match assembler.kind {
            EntityKind::Assembler | EntityKind::Miner | EntityKind::OffshorePump => {
                info_labels = "Speed:\nProd:\nPower:".to_string();
                info_values = [speed - 1.0, productivity - 1.0, consumption - 1.0]
                    .map(signed_percent)
                    .join("\n");
                if quality > 0.0 {
                    info_labels.push_str("\nQuality:");
                    info_values = format!("{info_values}\n{}", signed_percent(quality));
                }
            }
            EntityKind::Generator => {
                info_labels = "Power:".to_string();
                let percent = effectivity.unwrap_or(0.0) * 100.0;
                info_values = format!("{}%", optional_decimals(percent, 0));
            }
            _ => {}
        }

        let productive =
            |modules: &[ModuleQualityPair]| modules.iter().filter(|m| data[m.module].productivity > 0.0).count();
        let has_extra_productivity = node.extra_productivity_bonus() > 0.0 && self.extra_productivity_applies(node);
        let productivity_ticks = productive(node.assembler_modules())
            + (productive(node.beacon_modules()) as f64 * node.beacon_count()) as usize
            + usize::from(has_extra_productivity);

        let count = if assembler.is_missing {
            "---".to_string()
        } else {
            building_quantity_to_text(totals.assemblers, round_assemblers)
        };
        Some(RecipeView {
            recipe: node.recipe(),
            assembler: node.selected_assembler(),
            fuel: node.fuel(),
            fuel_remains: node.fuel_remains(data),
            assembler_modules: node.assembler_modules().to_vec(),
            beacon,
            neighbour_count: node.neighbour_count(),
            extra_productivity: node.extra_productivity_bonus(),
            low_priority: node.low_priority(),
            max_quality_steps: node.max_quality_steps(),
            consumption_multiplier: consumption,
            speed_multiplier: speed,
            productivity_multiplier: productivity,
            pollution_multiplier: node.pollution_multiplier(data),
            quality_multiplier: quality,
            assembler_speed: node.assembler_speed(data, rate_multiplier),
            assembler_energy_consumption: node.assembler_energy_consumption(data),
            assembler_pollution_production: node.assembler_pollution_production(),
            generator_minimum_temperature: node.generator_minimum_temperature(data),
            generator_maximum_temperature: node.generator_maximum_temperature(data),
            generator_effectivity: effectivity,
            generator_electrical_production: node.generator_electrical_production(data, temperature),
            totals,
            assembler_count_text: format!("x{count}"),
            info_labels,
            info_values,
            productivity_ticks,
            has_extra_productivity,
        })
    }
}
