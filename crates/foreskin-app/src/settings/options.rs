//! What the settings form edits (`SettingsForm.SettingsFormOptions`) and how confirming it is
//! applied (`MainForm.SettingsButton_Click`, `ApplySettingsDialogChanges`).

use foreskin_data::enabled::EnabledSet;
use foreskin_data::model::DataCache;
use foreskin_graph::graph::Graph;
use foreskin_graph::nodes::NodeDirection;
use foreskin_graph::selectors::{AssemblerStyle, ModuleStyle};
use foreskin_graph::session::Session;

use super::carrier::{BeltTier, InserterKind};
use super::store::{HAND_SIZES, Settings};

pub const QUALITY_STEPS: (u32, u32) = (1, 20);
pub const NODE_COUNT_MAX: i32 = 2000;
pub const ICONS_SIZE: (i32, i32) = (8, 256);
pub const LOW_PRIORITY_POWER: (f64, f64) = (1.0, 6.0);
pub const PULL_POWER: (f64, f64) = (0.0, 5.0);

/// Values of the form while it is open; nothing reaches the app before it is confirmed.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsOptions {
    /// The preset to use; the current one unless another is chosen.
    pub selected_preset: String,
    /// Forces a reload of the current preset (set by importing over it).
    pub require_reload: bool,
    pub quality_steps: u32,
    /// 0 Low, 1 Medium, 2 High.
    pub level_of_detail: i32,
    pub node_count_for_simple_view: i32,
    pub icons_size: i32,
    pub arrows_on_links: bool,
    pub simple_passthrough_nodes: bool,
    pub dynamic_link_width: bool,
    pub abbreviate_sci_packs: bool,
    pub show_recipe_tool_tip: bool,
    pub round_assembler_count: bool,
    pub locked_recipe_editor_position: bool,
    pub flag_ou_supplied_nodes: bool,
    pub flag_dark_mode: bool,
    pub show_error_arrows: bool,
    pub show_warning_arrows: bool,
    pub show_disconnected_arrows: bool,
    pub show_ou_supplied_arrows: bool,
    pub assembler_style: AssemblerStyle,
    pub module_style: ModuleStyle,
    pub node_direction: NodeDirection,
    pub smart_node_direction: bool,
    pub enable_extra_productivity_for_non_miners: bool,
    pub show_unavailable: bool,
    pub use_recipe_bw_filters: bool,
    pub low_priority_power: f64,
    pub pull_output_nodes: bool,
    pub pull_output_nodes_power: f64,
    pub inserter_hand_size: u32,
    pub bulk_inserter_hand_size: u32,
    pub show_belt_count: bool,
    pub belt_tier: BeltTier,
    pub show_inserter_count: bool,
    pub inserter_kind: InserterKind,
    pub check_for_updates: bool,
    pub enabled: EnabledSet,
}

impl SettingsOptions {
    /// The values the app has now.
    pub fn current(settings: &Settings, graph: &Graph, data: &DataCache) -> Self {
        Self {
            selected_preset: settings.current_preset_name.clone(),
            require_reload: false,
            quality_steps: graph.max_quality_steps,
            level_of_detail: settings.level_of_detail,
            node_count_for_simple_view: settings.node_count_for_simple_view,
            icons_size: settings.icons_size,
            arrows_on_links: settings.arrows_on_links,
            simple_passthrough_nodes: graph.default_to_simple_passthrough_nodes,
            dynamic_link_width: settings.dynamic_line_width,
            abbreviate_sci_packs: settings.abbreviate_sci_packs,
            show_recipe_tool_tip: settings.show_recipe_tool_tip,
            round_assembler_count: settings.round_assembler_count,
            locked_recipe_editor_position: settings.locked_recipe_editor_position,
            flag_ou_supplied_nodes: settings.flag_ou_supplied_nodes,
            flag_dark_mode: settings.flag_dark_mode,
            show_error_arrows: settings.show_error_arrows,
            show_warning_arrows: settings.show_warning_arrows,
            show_disconnected_arrows: settings.show_disconnected_arrows,
            show_ou_supplied_arrows: settings.show_ou_supplied_arrows,
            assembler_style: graph.assembler_style,
            module_style: graph.module_style,
            node_direction: graph.default_node_direction,
            smart_node_direction: settings.smart_node_direction,
            enable_extra_productivity_for_non_miners: graph.enable_extra_productivity_for_non_miners,
            show_unavailable: settings.show_unavailable,
            use_recipe_bw_filters: settings.use_recipe_bw_filters,
            low_priority_power: graph.low_priority_power,
            pull_output_nodes: graph.pull_output_nodes,
            pull_output_nodes_power: graph.pull_output_nodes_power,
            inserter_hand_size: settings.inserter_hand_size,
            bulk_inserter_hand_size: settings.bulk_inserter_hand_size,
            show_belt_count: settings.show_belt_count,
            belt_tier: settings.belt_tier,
            show_inserter_count: settings.show_inserter_count,
            inserter_kind: settings.inserter_kind,
            check_for_updates: settings.check_for_updates,
            enabled: EnabledSet::from_cache(data),
        }
    }

    /// Keeps the numbers within what the form's inputs allow (`NumericUpDown` limits).
    pub fn clamp(&mut self) {
        let (steps_min, steps_max) = QUALITY_STEPS;
        let (icons_min, icons_max) = ICONS_SIZE;
        let (low_min, low_max) = LOW_PRIORITY_POWER;
        let (pull_min, pull_max) = PULL_POWER;
        self.quality_steps = self.quality_steps.clamp(steps_min, steps_max);
        self.node_count_for_simple_view = self.node_count_for_simple_view.clamp(0, NODE_COUNT_MAX);
        self.icons_size = self.icons_size.clamp(icons_min, icons_max);
        self.low_priority_power = self.low_priority_power.clamp(low_min, low_max);
        self.pull_output_nodes_power = self.pull_output_nodes_power.clamp(pull_min, pull_max);
        let (hand_min, hand_max) = (*HAND_SIZES.start(), *HAND_SIZES.end());
        self.inserter_hand_size = self.inserter_hand_size.clamp(hand_min, hand_max);
        self.bulk_inserter_hand_size = self.bulk_inserter_hand_size.clamp(hand_min, hand_max);
    }

    /// A different preset, or a change of the recipe filter, needs the data loaded again.
    pub fn needs_reload(&self, settings: &Settings) -> bool {
        self.selected_preset != settings.current_preset_name
            || self.use_recipe_bw_filters != settings.use_recipe_bw_filters
            || self.require_reload
    }

    fn write_settings(&self, settings: &mut Settings) {
        settings.level_of_detail = self.level_of_detail;
        settings.node_count_for_simple_view = self.node_count_for_simple_view;
        settings.icons_size = self.icons_size;
        settings.arrows_on_links = self.arrows_on_links;
        settings.simple_passthrough_nodes = self.simple_passthrough_nodes;
        settings.dynamic_line_width = self.dynamic_link_width;
        settings.show_recipe_tool_tip = self.show_recipe_tool_tip;
        settings.locked_recipe_editor_position = self.locked_recipe_editor_position;
        settings.flag_ou_supplied_nodes = self.flag_ou_supplied_nodes;
        settings.flag_dark_mode = self.flag_dark_mode;
        settings.default_assembler_option = self.assembler_style.option();
        settings.default_module_option = self.module_style.option();
        settings.default_node_direction = i32::from(self.node_direction == NodeDirection::Down);
        settings.smart_node_direction = self.smart_node_direction;
        settings.show_error_arrows = self.show_error_arrows;
        settings.show_warning_arrows = self.show_warning_arrows;
        settings.show_disconnected_arrows = self.show_disconnected_arrows;
        settings.show_ou_supplied_arrows = self.show_ou_supplied_arrows;
        settings.round_assembler_count = self.round_assembler_count;
        settings.abbreviate_sci_packs = self.abbreviate_sci_packs;
        settings.enable_extra_productivity_for_non_miners = self.enable_extra_productivity_for_non_miners;
        settings.show_unavailable = self.show_unavailable;
        settings.inserter_hand_size = self.inserter_hand_size;
        settings.bulk_inserter_hand_size = self.bulk_inserter_hand_size;
        settings.show_belt_count = self.show_belt_count;
        settings.belt_tier = self.belt_tier;
        settings.show_inserter_count = self.show_inserter_count;
        settings.inserter_kind = self.inserter_kind;
        settings.check_for_updates = self.check_for_updates;
    }

    fn write_graph(&self, graph: &mut Graph) {
        graph.max_quality_steps = self.quality_steps;
        graph.default_to_simple_passthrough_nodes = self.simple_passthrough_nodes;
        graph.assembler_style = self.assembler_style;
        graph.module_style = self.module_style;
        graph.default_node_direction = self.node_direction;
        graph.enable_extra_productivity_for_non_miners = self.enable_extra_productivity_for_non_miners;
        graph.low_priority_power = self.low_priority_power;
        graph.pull_output_nodes_power = self.pull_output_nodes_power;
        graph.pull_output_nodes = self.pull_output_nodes;
    }

    /// Confirms the form. Returns whether the preset data has to be loaded again: then the
    /// enabled objects are not written (the new data keeps its own, as in C# where the
    /// reload opens the graph without its saved enables), the caller reloads the graph,
    /// which carries the new graph options along.
    pub fn apply(&self, settings: &mut Settings, session: &mut Session) -> bool {
        let reload = self.needs_reload(settings);
        if reload {
            settings.current_preset_name.clone_from(&self.selected_preset);
            settings.use_recipe_bw_filters = self.use_recipe_bw_filters;
        } else if let Some(data) = session.data_mut() {
            self.enabled.apply(data);
        } else {
            log::error!("The enabled objects cannot be changed while the data is in use");
        }
        self.write_settings(settings);
        session.update(|graph, data| {
            self.write_graph(graph);
            graph.update_node_max_qualities(data);
        });
        reload
    }
}
