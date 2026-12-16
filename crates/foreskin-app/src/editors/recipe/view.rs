//! The sections of the recipe editor, top to bottom. Drawing only: clicks come back as
//! [`RecipeCommand`]s.

use eframe::egui::{self, Color32, Ui};
use foreskin_data::model::{DataObject, EntityId, ModuleId};
use foreskin_graph::nodes::{RateType, RecipeNode};
use foreskin_graph::quality::ModuleQualityPair;
use foreskin_graph::session::{ModuleTarget, Session};

use super::info::{assembler_info, beacon_info};
use super::options::{self, Choice, Mark};
use super::template_pick;
use super::{
    BEACON_INPUT_HINTS, MACHINES_PER_BEACON_HINT, MAX_BEACONS, MAX_EXTRA_PRODUCTIVITY, MAX_NEIGHBOURS, RecipeCommand,
    RecipeEditor, machines_per_beacon, one_per_machine_beacon, recipe_node,
};
use crate::canvas::tooltips::energy;
use crate::editors::widgets::{ISSUE, Painting, SELECTED, number, row};

/// A labelled number input: its label, value and the command a change gives.
type Input = (&'static str, f64, fn(f64) -> RecipeCommand);

struct View<'a, 'b> {
    editor: &'a RecipeEditor,
    session: &'a Session,
    node: &'a RecipeNode,
    painting: &'a mut Painting<'b>,
    commands: Vec<RecipeCommand>,
}

fn fill(mark: Mark) -> Option<Color32> {
    match mark {
        Mark::Plain => None,
        Mark::Selected => Some(SELECTED),
        Mark::Issue => Some(ISSUE),
    }
}

pub fn show(ui: &mut Ui, editor: &RecipeEditor, session: &Session, painting: &mut Painting) -> Vec<RecipeCommand> {
    let Some(node) = recipe_node(session, editor.node) else {
        return Vec::new();
    };
    let mut view = View {
        editor,
        session,
        node,
        painting,
        commands: Vec::new(),
    };
    view.header(ui);
    view.rates(ui);
    ui.separator();
    view.assembler(ui);
    view.fuel(ui);
    view.modules(ui);
    view.beacon(ui);
    view.commands
}

impl View<'_, '_> {
    /// Key node, priority and the quality of what is picked.
    fn header(&mut self, ui: &mut Ui) {
        let data = self.session.data();
        let Some(node) = self.session.graph().node(self.editor.node) else {
            return;
        };
        ui.horizontal(|ui| {
            let mut key_node = node.is_key_node();
            if ui.checkbox(&mut key_node, "Key Node").changed() {
                self.commands.push(RecipeCommand::KeyNode(key_node));
            }
            let mut low_priority = self.node.low_priority();
            if ui.checkbox(&mut low_priority, "Low Priority Recipe").changed() {
                self.commands.push(RecipeCommand::LowPriority(low_priority));
            }
        });
        if node.is_key_node() {
            ui.horizontal(|ui| {
                ui.label("Title:");
                let mut title = self.editor.title.clone();
                if ui.text_edit_singleline(&mut title).changed() {
                    self.commands.push(RecipeCommand::Title(title));
                }
            });
        }
        ui.horizontal(|ui| {
            ui.label("Quality:");
            let selected = data[self.editor.selected_quality()].friendly_name();
            ui.add_enabled_ui(self.editor.qualities.len() > 1, |ui| {
                egui::ComboBox::from_id_salt("recipe-editor-quality")
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        for (index, &quality) in self.editor.qualities.iter().enumerate() {
                            let name = data[quality].friendly_name();
                            if ui.selectable_label(index == self.editor.quality, name).clicked() {
                                self.commands.push(RecipeCommand::Quality(index));
                            }
                        }
                    });
            });
        });
    }

    fn rates(&mut self, ui: &mut Ui) {
        let Some(node) = self.session.graph().node(self.editor.node) else {
            return;
        };
        let Some(info) = assembler_info(self.session, self.editor.node) else {
            return;
        };
        let manual = node.rate_type() == RateType::Manual;
        ui.horizontal(|ui| {
            if ui.radio(!manual, "Auto").clicked() {
                self.commands.push(RecipeCommand::RateType(RateType::Auto));
            }
            if ui.radio(manual, "Fixed").clicked() {
                self.commands.push(RecipeCommand::RateType(RateType::Manual));
            }
        });
        ui.horizontal(|ui| {
            ui.label(&info.rate_label);
            ui.add_enabled_ui(manual, |ui| {
                let value = self.editor.assemblers;
                if let Some(value) = number(ui, value, self.editor.max_assemblers, 1.0, 4) {
                    self.commands.push(RecipeCommand::Assemblers(value));
                }
            });
        });
    }

    fn assembler(&mut self, ui: &mut Ui) {
        let data = self.session.data();
        let quality = self.editor.selected_quality();
        let selected = self.node.selected_assembler();
        let Some(info) = assembler_info(self.session, self.editor.node) else {
            return;
        };
        ui.horizontal(|ui| {
            let icon = &data[selected.assembler].base().icon;
            self.painting.button(ui, icon, Some(selected.quality), None);
            ui.strong(info.title.as_str());
        });
        let choices = options::assemblers(data, self.node, quality);
        self.entities(ui, &choices, RecipeCommand::Assembler);

        egui::Grid::new("recipe-editor-assembler").show(ui, |ui| {
            let effect = |ui: &mut Ui, label: &str, percent: &str, value: &str| {
                ui.label(label);
                ui.label(percent);
                ui.label(value);
                ui.end_row();
            };
            effect(ui, "Energy:", &info.energy_percent, &info.energy);
            if let Some(effects) = &info.effects {
                effect(ui, "Speed:", &effects.speed_percent, &effects.speed);
                effect(ui, "Productivity:", &effects.productivity_percent, "");
                effect(ui, "Pollution:", &effects.pollution_percent, &info.pollution);
                effect(ui, "Quality:", &effects.quality_percent, "");
            } else {
                effect(ui, "", "", &info.pollution);
            }
        });
        if let Some(temperature) = &info.temperature {
            ui.horizontal(|ui| {
                ui.label("Temperature range:");
                ui.label(temperature);
            });
        }
        if options::shows_neighbours(data, self.node) {
            ui.horizontal(|ui| {
                ui.label("Average # of neighbours:");
                if let Some(value) = number(ui, self.editor.neighbours, MAX_NEIGHBOURS, 0.05, 2) {
                    self.commands.push(RecipeCommand::Neighbours(value));
                }
            });
        }
        if options::shows_extra_productivity(self.session.graph(), data, self.node) {
            ui.horizontal(|ui| {
                ui.label("Extra Productivity Bonus (%):");
                let value = self.editor.extra_productivity;
                if let Some(value) = number(ui, value, MAX_EXTRA_PRODUCTIVITY, 10.0, 0) {
                    self.commands.push(RecipeCommand::ExtraProductivity(value));
                }
            });
        }
    }

    fn entities(&mut self, ui: &mut Ui, choices: &[Choice<EntityId>], command: fn(EntityId) -> RecipeCommand) {
        let data = self.session.data();
        let quality = self.editor.selected_quality();
        ui.horizontal_wrapped(|ui| {
            for choice in choices {
                let base = data[choice.value].base();
                let response = self.painting.button(ui, &base.icon, Some(quality), fill(choice.mark));
                if response.clicked() {
                    self.commands.push(command(choice.value));
                }
                response.on_hover_text(data[choice.value].friendly_name());
            }
        });
    }

    fn fuel(&mut self, ui: &mut Ui) {
        let data = self.session.data();
        if !data[self.node.assembler()].is_burner() {
            return;
        }
        ui.separator();
        ui.horizontal(|ui| {
            let name = match self.node.fuel() {
                Some(fuel) => {
                    self.painting.button(ui, &data[fuel].base().icon, None, None);
                    data[fuel].friendly_name()
                }
                None => "-none-",
            };
            ui.strong(format!("Fuel: {name}"));
        });
        ui.horizontal_wrapped(|ui| {
            for choice in options::fuels(data, self.node) {
                let item = &data[choice.value];
                let response = self.painting.button(ui, &item.base().icon, None, fill(choice.mark));
                if response.clicked() {
                    self.commands.push(RecipeCommand::Fuel(choice.value));
                }
                let value = energy(item.fuel_value, "J");
                response.on_hover_text(format!("{}\nFuel value: {value}", item.friendly_name()));
            }
        });
    }

    fn modules(&mut self, ui: &mut Ui) {
        let data = self.session.data();
        if !options::shows_assembler_modules(data, self.node) {
            return;
        }
        ui.separator();
        let slots = data[self.node.assembler()].module_slots;
        ui.label(format!("Modules ({}/{slots}):", self.node.assembler_modules().len()));
        let selected = options::selected_assembler_modules(data, self.node);
        self.selected_modules(ui, ModuleTarget::Assembler, &selected);
        ui.label("Module Options:");
        let choices = options::assembler_module_options(data, self.node);
        self.module_options(ui, ModuleTarget::Assembler, &choices);
    }

    fn selected_modules(&mut self, ui: &mut Ui, target: ModuleTarget, modules: &[Choice<ModuleQualityPair>]) {
        let data = self.session.data();
        ui.horizontal_wrapped(|ui| {
            for (index, choice) in modules.iter().enumerate() {
                let module = &data[choice.value.module];
                let quality = Some(choice.value.quality);
                let response = self
                    .painting
                    .button(ui, &module.base().icon, quality, fill(choice.mark));
                if response.clicked() {
                    self.commands.push(RecipeCommand::RemoveModule(target, index));
                } else if response.secondary_clicked() {
                    self.commands.push(RecipeCommand::RemoveModules(target, index));
                }
                response.on_hover_text(module.friendly_name());
            }
        });
    }

    fn module_options(&mut self, ui: &mut Ui, target: ModuleTarget, modules: &[Choice<ModuleId>]) {
        let data = self.session.data();
        let quality = self.editor.selected_quality();
        let free = RecipeEditor::has_free_slot(self.session, self.editor.node, target);
        ui.add_enabled_ui(free, |ui| {
            ui.horizontal_wrapped(|ui| {
                for choice in modules {
                    let module = &data[choice.value];
                    let response = self
                        .painting
                        .button(ui, &module.base().icon, Some(quality), fill(choice.mark));
                    if response.clicked() {
                        self.commands.push(RecipeCommand::AddModule(target, choice.value));
                    } else if response.secondary_clicked() {
                        self.commands.push(RecipeCommand::FillModules(target, choice.value));
                    }
                    response.on_hover_text(module.friendly_name());
                }
            });
        });
    }

    fn beacon(&mut self, ui: &mut Ui) {
        let data = self.session.data();
        let choices = options::beacons(data, self.node, self.editor.selected_quality());
        if choices.is_empty() {
            return;
        }
        ui.separator();
        let info = beacon_info(self.session, self.editor.node);
        ui.horizontal(|ui| {
            match (self.node.beacon(), &info) {
                (Some(selected), Some(info)) => {
                    let icon = &data[selected.beacon].base().icon;
                    self.painting.button(ui, icon, Some(selected.quality), None);
                    ui.strong(info.title.as_str());
                }
                _ => {
                    ui.strong("Beacon: -none-");
                }
            }
            if ui.button("From template...").clicked() {
                self.commands.push(RecipeCommand::OpenTemplates);
            }
        });
        if let Some(picker) = &self.editor.picker {
            self.commands.extend(template_pick::show(ui.ctx(), picker));
        }
        self.entities(ui, &choices, RecipeCommand::Beacon);
        let Some(info) = info else {
            // No inputs to put the note under.
            if let Some(note) = &self.editor.note {
                ui.label(note.as_str());
            }
            return;
        };

        egui::Grid::new("recipe-editor-beacon").show(ui, |ui| {
            row(ui, "Energy:", &info.energy);
            row(ui, "Modules:", &info.module_slots);
            row(ui, "Efficiency:", &info.efficiency);
            row(ui, "Total Energy:", &info.total_energy);
            row(ui, "#Beacons:", &info.total_beacons);
        });
        ui.horizontal(|ui| {
            let single = one_per_machine_beacon(self.session, self.node);
            let per_machine: Input = if single {
                (
                    MACHINES_PER_BEACON_HINT.0,
                    machines_per_beacon(self.editor.beacons_per_assembler),
                    RecipeCommand::MachinesPerBeacon,
                )
            } else {
                (
                    "/Assembler:",
                    self.editor.beacons_per_assembler,
                    RecipeCommand::BeaconsPerAssembler,
                )
            };
            let inputs: [Input; 3] = [
                ("# Beacons:", self.editor.beacon_count, RecipeCommand::BeaconCount),
                per_machine,
                ("Additional:", self.editor.beacons_const, RecipeCommand::BeaconsConst),
            ];
            let mut hints = BEACON_INPUT_HINTS.map(|(_, hint)| hint);
            if single {
                hints[1] = MACHINES_PER_BEACON_HINT.1;
            }
            for ((label, value, command), hint) in inputs.into_iter().zip(hints) {
                ui.label(label).on_hover_text(hint);
                if let Some(value) = number(ui, value, MAX_BEACONS, 1.0, 2) {
                    self.commands.push(command(value));
                }
            }
        });
        if let Some(note) = &self.editor.note {
            ui.label(note.as_str());
        }

        if options::shows_beacon_modules(data, self.node) {
            let slots = options::beacon_slots(data, self.node);
            ui.label(format!("Modules ({}/{slots}):", self.node.beacon_modules().len()));
            let selected = options::selected_beacon_modules(data, self.node);
            self.selected_modules(ui, ModuleTarget::Beacon, &selected);
            ui.label("Module Options:");
            let choices = options::beacon_module_options(data, self.node);
            self.module_options(ui, ModuleTarget::Beacon, &choices);
        }
    }
}
