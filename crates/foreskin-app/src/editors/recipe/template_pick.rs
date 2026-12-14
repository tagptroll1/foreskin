//! "From template...": fills the beacon numbers from a segment template of the library.
//! One shot: the node keeps only the numbers, not the template.

use eframe::egui::{self, Order};
use foreskin_data::model::EntityId;
use foreskin_template::{Entry, StatsError, Template};

use super::{MAX_BEACONS, RecipeCommand};

/// What a template says about the beacons of one machine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Numbers {
    /// Beacons reaching each machine (`# Beacons`).
    pub reaching: f64,
    /// Beacons built per machine (`/Assembler`).
    pub per_machine: f64,
}

/// A library template for the machine of the node.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub name: String,
    /// The beacon prototype names the template uses.
    pub beacons: Vec<String>,
    /// The error is why the template cannot be used.
    pub numbers: Result<Numbers, StatsError>,
}

impl Candidate {
    pub fn new(template: &Template) -> Self {
        let numbers = template.stats().map(|stats| Numbers {
            reaching: stats.reach_avg,
            per_machine: stats.beacons_per_crafter,
        });
        Self {
            name: template.name.clone(),
            beacons: template.beacon_types().into_iter().map(String::from).collect(),
            numbers,
        }
    }
}

/// The templates whose machine is `machine`, in the order of `entries`.
pub fn matching(entries: &[Entry], machine: &str) -> Vec<Candidate> {
    entries
        .iter()
        .filter(|entry| entry.template.machine() == Some(machine))
        .map(|entry| Candidate::new(&entry.template))
        .collect()
}

/// The open popup.
#[derive(Debug, Clone, PartialEq)]
pub struct Picker {
    /// The display name of the assembler.
    pub machine: String,
    pub candidates: Vec<Candidate>,
}

/// What picking a template does.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub commands: Vec<RecipeCommand>,
    /// Shown under the inputs.
    pub note: Option<String>,
}

/// The commands for `numbers`. `available` are the beacons this node offers, by prototype name;
/// `selected` is the beacon of the node.
pub fn plan(
    numbers: Numbers,
    template_beacons: &[String],
    available: &[(EntityId, String)],
    selected: Option<EntityId>,
) -> Plan {
    let mut commands = Vec::new();
    let mut note = None;
    if let [name] = template_beacons {
        match available.iter().find(|(_, available)| available == name) {
            Some(&(id, _)) => {
                if selected != Some(id) {
                    commands.push(RecipeCommand::Beacon(id));
                }
            }
            None => note = Some(unset_note(name)),
        }
    } else if !template_beacons.is_empty() {
        note = Some(unset_note(&template_beacons.join(", ")));
    }
    commands.push(RecipeCommand::BeaconCount(numbers.reaching.clamp(0.0, MAX_BEACONS)));
    commands.push(RecipeCommand::BeaconsPerAssembler(
        numbers.per_machine.clamp(0.0, MAX_BEACONS),
    ));
    Plan { commands, note }
}

fn unset_note(name: &str) -> String {
    format!("Template beacon {name} not set: pick the beacon yourself.")
}

/// The popup; `None` until a row is picked or it is closed.
pub fn show(ctx: &egui::Context, picker: &Picker) -> Option<RecipeCommand> {
    let mut open = true;
    let mut command = None;
    egui::Window::new("Segment templates")
        .order(Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(ctx, |ui| {
            if picker.candidates.is_empty() {
                ui.label(format!(
                    "No templates for {}. Make one in the map's Templates editor.",
                    picker.machine
                ));
                return;
            }
            for (index, candidate) in picker.candidates.iter().enumerate() {
                ui.horizontal(|ui| match &candidate.numbers {
                    Ok(numbers) => {
                        if ui.button(&candidate.name).clicked() {
                            command = Some(RecipeCommand::ApplyTemplate(index));
                        }
                        ui.label(format!(
                            "{:.2} beacons reaching, {:.2} per machine",
                            numbers.reaching, numbers.per_machine
                        ));
                    }
                    Err(error) => {
                        ui.add_enabled(false, egui::Button::new(&candidate.name))
                            .on_disabled_hover_text(error.to_string());
                    }
                });
            }
        });
    if command.is_none() && (!open || ctx.input(|i| i.key_pressed(egui::Key::Escape))) {
        command = Some(RecipeCommand::CloseTemplates);
    }
    command
}
