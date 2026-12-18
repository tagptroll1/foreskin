//! The "Graph Options" tab.

use std::ops::RangeInclusive;

use eframe::egui::{self, emath::Numeric};
use foreskin_graph::nodes::NodeDirection;
use foreskin_graph::selectors::{AssemblerStyle, ModuleStyle};

use super::carrier::{BeltTier, InserterKind};
use super::options::{ICONS_SIZE, LOW_PRIORITY_POWER, NODE_COUNT_MAX, PULL_POWER, QUALITY_STEPS, SettingsOptions};

const DIRECTIONS: [NodeDirection; 2] = [NodeDirection::Up, NodeDirection::Down];

fn direction_name(direction: NodeDirection) -> &'static str {
    match direction {
        NodeDirection::Up => "Up (default)",
        NodeDirection::Down => "Down",
    }
}

fn style_box<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    id: &str,
    value: &mut T,
    all: &[T],
    name: impl Fn(T) -> &'static str,
) {
    let combo = egui::ComboBox::from_id_salt(id).selected_text(name(*value));
    combo.show_ui(ui, |ui| {
        for &style in all {
            ui.selectable_value(value, style, name(style));
        }
    });
}

fn integer<N: Numeric>(ui: &mut egui::Ui, value: &mut N, range: RangeInclusive<N>) {
    ui.add(egui::DragValue::new(value).range(range));
}

/// A number with one decimal, like the inputs of the solver options.
fn decimal(ui: &mut egui::Ui, value: &mut f64, range: RangeInclusive<f64>, speed: f64) {
    let drag = egui::DragValue::new(value).range(range).speed(speed);
    ui.add(drag.fixed_decimals(1));
}

fn graph_options(ui: &mut egui::Ui, o: &mut SettingsOptions) {
    ui.group(|ui| {
        ui.set_width(ui.available_width());
        ui.strong("Graph Options");
        ui.horizontal(|ui| {
            ui.label("Maximum Quality Steps");
            integer(ui, &mut o.quality_steps, QUALITY_STEPS.0..=QUALITY_STEPS.1);
        });
        ui.horizontal(|ui| {
            ui.label("Level of detail:");
            ui.radio_value(&mut o.level_of_detail, 0, "Low");
            ui.radio_value(&mut o.level_of_detail, 1, "Med");
            ui.radio_value(&mut o.level_of_detail, 2, "High");
        });
        ui.horizontal(|ui| {
            ui.label("Maximum number of graphical objects:");
            integer(ui, &mut o.node_count_for_simple_view, 0..=NODE_COUNT_MAX);
        });
        ui.horizontal(|ui| {
            ui.label("Icon Size in icon view:");
            integer(ui, &mut o.icons_size, ICONS_SIZE.0..=ICONS_SIZE.1);
        });
        ui.checkbox(&mut o.flag_dark_mode, "Enable Dark Mode");
        ui.checkbox(
            &mut o.arrows_on_links,
            "Draw arrows to show direction on link lines (non-dynamic link-width)",
        );
        ui.checkbox(&mut o.dynamic_link_width, "Dynamic link-width");
        ui.checkbox(&mut o.abbreviate_sci_packs, "Abbreviate science packs");
        ui.checkbox(&mut o.show_recipe_tool_tip, "Show recipe tool tip");
        ui.checkbox(&mut o.round_assembler_count, "Round building count");
        ui.checkbox(
            &mut o.locked_recipe_editor_position,
            "Lock recipe editor to top left corner",
        );
        ui.checkbox(&mut o.flag_ou_supplied_nodes, "Flag over or under supplied nodes");
        ui.horizontal(|ui| {
            ui.checkbox(&mut o.show_belt_count, "Show belts needed on item tabs");
            style_box(ui, "belt-tier", &mut o.belt_tier, &BeltTier::ALL, BeltTier::name);
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut o.show_inserter_count, "Show inserters needed on item tabs");
            style_box(
                ui,
                "inserter-kind",
                &mut o.inserter_kind,
                &InserterKind::ALL,
                InserterKind::name,
            );
        });
    });
}

fn guide_arrows(ui: &mut egui::Ui, o: &mut SettingsOptions) {
    ui.group(|ui| {
        ui.set_width(ui.available_width());
        ui.strong("Guide-Arrows:");
        ui.checkbox(&mut o.show_error_arrows, "Display arrows pointing to any node errors");
        ui.checkbox(
            &mut o.show_warning_arrows,
            "Display arrows pointing to any node warnings",
        );
        ui.checkbox(
            &mut o.show_disconnected_arrows,
            "Display arrows pointing to any node with missing links",
        );
        ui.checkbox(
            &mut o.show_ou_supplied_arrows,
            "Display arrows pointing to any under-supplied or over-producing node",
        );
    });
}

fn defaults(ui: &mut egui::Ui, o: &mut SettingsOptions) {
    ui.group(|ui| {
        ui.set_width(ui.available_width());
        ui.strong("Defaults");
        ui.horizontal(|ui| {
            ui.label("Assemblers:");
            style_box(
                ui,
                "assembler-style",
                &mut o.assembler_style,
                &AssemblerStyle::ALL,
                AssemblerStyle::name,
            );
            ui.label("Modules:");
            style_box(
                ui,
                "module-style",
                &mut o.module_style,
                &ModuleStyle::ALL,
                ModuleStyle::name,
            );
        });
        ui.horizontal(|ui| {
            ui.label("Node Direction:");
            style_box(
                ui,
                "default-node-direction",
                &mut o.node_direction,
                &DIRECTIONS,
                direction_name,
            );
            ui.checkbox(&mut o.smart_node_direction, "Smart Direction");
        });
        ui.checkbox(
            &mut o.simple_passthrough_nodes,
            "Use simple-draw passthrough nodes as default",
        );
    });
}

fn advanced(ui: &mut egui::Ui, o: &mut SettingsOptions) {
    ui.group(|ui| {
        ui.set_width(ui.available_width());
        ui.strong("Advanced");
        ui.checkbox(
            &mut o.enable_extra_productivity_for_non_miners,
            "Enable extra productivity bonus for all entities (instead of only miners)",
        );
        ui.checkbox(&mut o.show_unavailable, "Show unavailable items (DEV)");
        // The form shows the opposite of the setting.
        let mut barreling = !o.use_recipe_bw_filters;
        let response = ui.checkbox(&mut barreling, "Load barreling & crating recipes (DEV)");
        if response.changed() {
            o.use_recipe_bw_filters = !barreling;
        }
    });
}

fn solver(ui: &mut egui::Ui, o: &mut SettingsOptions) {
    ui.group(|ui| {
        ui.set_width(ui.available_width());
        ui.strong("Advanced (Solver options)");
        ui.horizontal(|ui| {
            ui.label("Low priority multiplier   (10^n, 2 default):");
            let range = LOW_PRIORITY_POWER.0..=LOW_PRIORITY_POWER.1;
            decimal(ui, &mut o.low_priority_power, range, 0.2);
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut o.pull_output_nodes, "Maximize output nodes:   Power (10^n):");
            decimal(ui, &mut o.pull_output_nodes_power, PULL_POWER.0..=PULL_POWER.1, 0.1);
        });
    });
}

fn updates(ui: &mut egui::Ui, o: &mut SettingsOptions) {
    ui.group(|ui| {
        ui.set_width(ui.available_width());
        ui.strong("Updates");
        ui.checkbox(&mut o.check_for_updates, "Check for updates on startup");
    });
}

pub(super) fn show(ui: &mut egui::Ui, o: &mut SettingsOptions) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        graph_options(ui, o);
        guide_arrows(ui, o);
        defaults(ui, o);
        advanced(ui, o);
        solver(ui, o);
        updates(ui, o);
    });
}
