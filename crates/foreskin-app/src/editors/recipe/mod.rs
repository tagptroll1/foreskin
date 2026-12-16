//! The state of the recipe editor (`EditRecipePanel`) and the session commands its controls
//! issue. [`options`] lists what can be picked, [`info`] the numbers shown, `view` draws.
//!
//! The inputs hold their own values, as in C#: picking a beacon (or anything that sets up the
//! beacons again) writes the beacon inputs back to the node.

pub mod info;
pub mod options;
pub mod template_pick;
mod view;

use foreskin_data::model::{DataObject, EntityId, ItemId, ModuleId, QualityId};
use foreskin_graph::nodes::{NodeId, NodeKind, RateType, RecipeNode};
use foreskin_graph::quality::{AssemblerQualityPair, BeaconQualityPair, ModuleQualityPair};
use foreskin_graph::session::{ModuleTarget, Session};
use foreskin_template::Library;

pub(super) use view::show;

/// The limits of the beacon and neighbour inputs.
pub const MAX_BEACONS: f64 = 1000.0;

/// The labels of the three beacon number inputs and the text shown when hovering each.
pub(super) const BEACON_INPUT_HINTS: [(&str, &str); 3] = [
    (
        "# Beacons:",
        "Beacons reaching each machine. Sets the speed, productivity and power effect on the machines. Does not change how many beacons are counted as built.",
    ),
    (
        "/Assembler:",
        "Beacons built per machine, used for the #Beacons count and beacon power. Shared beacons count partly: a beacon shared by 2 machines is 0.5 per machine, one big beacon covering 8 machines is 0.125.",
    ),
    (
        "Additional:",
        "Extra beacons built for the whole node on top of /Assembler, e.g. row end caps. Added once, not per machine.",
    ),
];

/// Replaces "/Assembler:" for one-per-machine beacons.
pub(super) const MACHINES_PER_BEACON_HINT: (&str, &str) = (
    "Machines/Beacon:",
    "Machines covered by one beacon. This beacon disables a machine reached by more than one, so each machine gets at most one. 8 machines per beacon = 1 beacon built for every 8 machines.",
);

/// Machines per beacon as shown for the stored beacons per machine.
pub fn machines_per_beacon(beacons_per_assembler: f64) -> f64 {
    if beacons_per_assembler > 0.0 {
        1.0 / beacons_per_assembler
    } else {
        0.0
    }
}

/// Whether the node's selected beacon allows at most one beacon per machine.
pub fn one_per_machine_beacon(session: &Session, node: &RecipeNode) -> bool {
    let data = session.data();
    let beacon = node.beacon().and_then(|selected| data[selected.beacon].beacon());
    beacon.is_some_and(|beacon| beacon.one_per_machine())
}

pub const MAX_NEIGHBOURS: f64 = 100.0;
/// In percent.
pub const MAX_EXTRA_PRODUCTIVITY: f64 = 100_000.0;

/// What a control of the recipe editor does.
#[derive(Debug, Clone, PartialEq)]
pub enum RecipeCommand {
    /// The quality dropdown: what is picked from now on has this quality.
    Quality(usize),
    Assembler(EntityId),
    Fuel(ItemId),
    /// Left click on a module option.
    AddModule(ModuleTarget, ModuleId),
    /// Right click on a module option.
    FillModules(ModuleTarget, ModuleId),
    /// Left click on a selected module.
    RemoveModule(ModuleTarget, usize),
    /// Right click on a selected module: every one like it.
    RemoveModules(ModuleTarget, usize),
    /// Picking the selected beacon again removes it.
    Beacon(EntityId),
    RateType(RateType),
    /// "# of Assemblers".
    Assemblers(f64),
    BeaconCount(f64),
    BeaconsPerAssembler(f64),
    /// "Machines/Beacon" of a one-per-machine beacon: stores `1 / value` beacons per machine.
    MachinesPerBeacon(f64),
    BeaconsConst(f64),
    Neighbours(f64),
    /// In percent.
    ExtraProductivity(f64),
    LowPriority(bool),
    KeyNode(bool),
    Title(String),
    /// "From template...": the window reads the library and lists the templates.
    OpenTemplates,
    CloseTemplates,
    /// Fills the beacon from the listed template of this index.
    ApplyTemplate(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecipeEditor {
    pub node: NodeId,
    /// The entries of the quality dropdown.
    pub qualities: Vec<QualityId>,
    pub quality: usize,
    pub assemblers: f64,
    pub max_assemblers: f64,
    pub beacon_count: f64,
    pub beacons_per_assembler: f64,
    pub beacons_const: f64,
    pub neighbours: f64,
    /// In percent.
    pub extra_productivity: f64,
    pub title: String,
    /// The template popup, while open.
    pub picker: Option<template_pick::Picker>,
    /// Shown under the beacon inputs until the editor closes.
    pub note: Option<String>,
}

pub fn recipe_node(session: &Session, id: NodeId) -> Option<&RecipeNode> {
    match session.graph().node(id)?.kind() {
        NodeKind::Recipe(recipe) => Some(recipe),
        _ => None,
    }
}

fn limited(value: f64, max: f64) -> f64 {
    value.min(max).max(0.0)
}

impl RecipeEditor {
    /// `None` if `node` is not a recipe node.
    pub fn open(session: &mut Session, node: NodeId) -> Option<Self> {
        let recipe = recipe_node(session, node)?;
        let (graph, data) = (session.graph(), session.data());
        let found = graph.node(node)?;
        let mut qualities: Vec<QualityId> = data.available_qualities().filter(|&q| data[q].enabled()).collect();
        if qualities.is_empty() {
            qualities.push(data.default_quality());
        }
        let quality = graph
            .default_assembler_quality
            .and_then(|default| qualities.iter().position(|&q| q == default))
            .unwrap_or(0);
        let max_assemblers = graph.max_desired_set_value(node);
        let assemblers = match found.rate_type() {
            RateType::Auto => graph.actual_set_value(data, node),
            RateType::Manual => graph.desired_set_value(data, node),
        };
        let editor = Self {
            node,
            qualities,
            quality,
            assemblers: limited(assemblers, max_assemblers),
            max_assemblers,
            beacon_count: limited(recipe.beacon_count(), MAX_BEACONS),
            beacons_per_assembler: limited(recipe.beacons_per_assembler(), MAX_BEACONS),
            beacons_const: limited(recipe.beacons_const(), MAX_BEACONS),
            neighbours: limited(recipe.neighbour_count(), MAX_NEIGHBOURS),
            extra_productivity: limited(recipe.extra_productivity_bonus() * 100.0, MAX_EXTRA_PRODUCTIVITY),
            title: found.key_node_title().to_string(),
            picker: None,
            note: None,
        };
        editor.write_beacon_values(session);
        Some(editor)
    }

    pub fn selected_quality(&self) -> QualityId {
        self.qualities[self.quality.min(self.qualities.len() - 1)]
    }

    /// `SetBeaconValues`: with a beacon, the node takes the values of the inputs.
    fn write_beacon_values(&self, session: &mut Session) {
        let values = [self.beacon_count, self.beacons_per_assembler, self.beacons_const];
        let differs = recipe_node(session, self.node).is_some_and(|node| {
            node.beacon().is_some()
                && values != [node.beacon_count(), node.beacons_per_assembler(), node.beacons_const()]
        });
        if differs {
            self.edit(session, |node| {
                node.set_beacon_count(values[0]);
                node.set_beacons_per_assembler(values[1]);
                node.set_beacons_const(values[2]);
            });
        }
    }

    fn edit(&self, session: &mut Session, change: impl FnOnce(&mut RecipeNode)) {
        if let Err(error) = session.edit_recipe(self.node, |_, node, _| change(node)) {
            log::error!("{error}");
        }
    }

    /// Whether another module of this kind fits.
    pub fn has_free_slot(session: &Session, node: NodeId, target: ModuleTarget) -> bool {
        let Some(node) = recipe_node(session, node) else {
            return false;
        };
        let (used, entity) = match target {
            ModuleTarget::Assembler => (node.assembler_modules().len(), Some(node.assembler())),
            ModuleTarget::Beacon => (node.beacon_modules().len(), node.beacon().map(|b| b.beacon)),
        };
        entity.is_some_and(|entity| (used as i64) < i64::from(session.data()[entity].module_slots))
    }

    /// Reads the library now and lists the templates made for the assembler of the node.
    pub fn open_templates(&mut self, session: &Session, library: &Library) {
        let Some(node) = recipe_node(session, self.node) else {
            return;
        };
        let assembler = &session.data()[node.assembler()];
        let entries = library.list().unwrap_or_else(|error| {
            log::error!("The templates could not be listed: {error}");
            Vec::new()
        });
        self.picker = Some(template_pick::Picker {
            machine: assembler.friendly_name().to_string(),
            candidates: template_pick::matching(&entries, assembler.name()),
        });
    }

    fn apply_template(&mut self, session: &mut Session, index: usize) {
        let candidate = self.picker.as_ref().and_then(|picker| picker.candidates.get(index));
        let Some((Ok(numbers), beacons)) = candidate.map(|c| (c.numbers, c.beacons.clone())) else {
            return;
        };
        let Some(node) = recipe_node(session, self.node) else {
            return;
        };
        let data = session.data();
        let available: Vec<(EntityId, String)> = options::beacons(data, node, self.selected_quality())
            .iter()
            .map(|choice| (choice.value, data[choice.value].name().to_string()))
            .collect();
        let selected = node.beacon().map(|pair| pair.beacon);
        let plan = template_pick::plan(numbers, &beacons, &available, selected);
        self.picker = None;
        self.note = plan.note;
        for command in plan.commands {
            self.apply(session, command);
        }
    }

    pub fn apply(&mut self, session: &mut Session, command: RecipeCommand) {
        let id = self.node;
        if recipe_node(session, id).is_none() {
            return;
        }
        let quality = self.selected_quality();
        let result = match command {
            RecipeCommand::Quality(index) => {
                self.quality = index.min(self.qualities.len() - 1);
                let quality = self.selected_quality();
                session.update(|graph, _| graph.default_assembler_quality = Some(quality));
                self.write_beacon_values(session);
                Ok(())
            }
            RecipeCommand::Assembler(assembler) => {
                // The list was made for the old machine.
                self.picker = None;
                let pair = AssemblerQualityPair::new(assembler, quality);
                let result = session.edit_recipe(id, |data, node, fuels| node.change_assembler(data, pair, fuels));
                self.write_beacon_values(session);
                result
            }
            RecipeCommand::Fuel(fuel) => {
                session.edit_recipe(id, |data, node, fuels| node.change_fuel(data, Some(fuel), fuels))
            }
            RecipeCommand::AddModule(target, module) if Self::has_free_slot(session, id, target) => {
                session.add_module(id, target, ModuleQualityPair::new(module, quality))
            }
            RecipeCommand::FillModules(target, module) if Self::has_free_slot(session, id, target) => {
                session.fill_modules(id, target, ModuleQualityPair::new(module, quality))
            }
            RecipeCommand::AddModule(..) | RecipeCommand::FillModules(..) => Ok(()),
            RecipeCommand::RemoveModule(target, index) => session.remove_module_at(id, target, index),
            RecipeCommand::RemoveModules(target, index) => {
                let module = recipe_node(session, id).and_then(|node| {
                    let modules = match target {
                        ModuleTarget::Assembler => node.assembler_modules(),
                        ModuleTarget::Beacon => node.beacon_modules(),
                    };
                    modules.get(index).copied()
                });
                match module {
                    Some(module) => session.remove_modules(id, target, module),
                    None => Ok(()),
                }
            }
            RecipeCommand::Beacon(beacon) => {
                let pair = BeaconQualityPair::new(beacon, quality);
                let selected = recipe_node(session, id).and_then(RecipeNode::beacon);
                let result = session.edit_recipe(id, |data, node, _| {
                    if selected == Some(pair) {
                        node.clear_beacon();
                    } else {
                        node.choose_beacon(data, Some(pair));
                    }
                });
                self.write_beacon_values(session);
                result
            }
            RecipeCommand::RateType(rate_type) => {
                if session.graph().node(id).is_some_and(|n| n.rate_type() != rate_type) {
                    session.set_rate_type(id, rate_type);
                    session.set_desired_set_value(id, self.assemblers);
                }
                Ok(())
            }
            RecipeCommand::Assemblers(value) => {
                self.assemblers = limited(value, self.max_assemblers);
                if session.graph().desired_set_value(session.data(), id) != self.assemblers {
                    session.set_desired_set_value(id, self.assemblers);
                }
                Ok(())
            }
            RecipeCommand::BeaconCount(value) => {
                let old = self.beacon_count;
                self.beacon_count = limited(value, MAX_BEACONS);
                // Deliberate divergence from Foreman 2.0: leaving 0 beacons builds one per machine.
                if old == 0.0 && self.beacon_count > 0.0 && self.beacons_per_assembler == 0.0 {
                    self.beacons_per_assembler = 1.0;
                }
                self.write_beacon_values(session);
                Ok(())
            }
            RecipeCommand::BeaconsPerAssembler(value) => {
                self.beacons_per_assembler = limited(value, MAX_BEACONS);
                self.write_beacon_values(session);
                Ok(())
            }
            RecipeCommand::MachinesPerBeacon(value) => {
                let per = if value > 0.0 { 1.0 / value } else { 0.0 };
                self.beacons_per_assembler = limited(per, MAX_BEACONS);
                self.write_beacon_values(session);
                Ok(())
            }
            RecipeCommand::BeaconsConst(value) => {
                self.beacons_const = limited(value, MAX_BEACONS);
                self.write_beacon_values(session);
                Ok(())
            }
            RecipeCommand::Neighbours(value) => {
                self.neighbours = limited(value, MAX_NEIGHBOURS);
                let value = self.neighbours;
                session.edit_recipe(id, |_, node, _| node.set_neighbour_count(value))
            }
            RecipeCommand::ExtraProductivity(value) => {
                self.extra_productivity = limited(value, MAX_EXTRA_PRODUCTIVITY);
                let bonus = self.extra_productivity / 100.0;
                session.edit_recipe(id, |_, node, _| node.set_extra_productivity_bonus(bonus))
            }
            RecipeCommand::LowPriority(low_priority) => session.set_low_priority(id, low_priority),
            RecipeCommand::KeyNode(key_node) => {
                session.set_key_node(id, key_node);
                if let Some(node) = session.graph().node(id) {
                    self.title = node.key_node_title().to_string();
                }
                Ok(())
            }
            RecipeCommand::Title(title) => {
                session.set_key_node_title(id, &title);
                self.title = title;
                Ok(())
            }
            // The window reads the library: see `open_templates`.
            RecipeCommand::OpenTemplates => Ok(()),
            RecipeCommand::CloseTemplates => {
                self.picker = None;
                Ok(())
            }
            RecipeCommand::ApplyTemplate(index) => {
                self.apply_template(session, index);
                Ok(())
            }
        };
        if let Err(error) = result {
            log::error!("{error}");
        }
    }
}
