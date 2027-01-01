//! The "Build" side panel: the selection and the searchable list of what can be built.

use std::collections::BTreeMap;

use eframe::egui::{self, Pos2, vec2};
use foreskin_data::model::DataCache;
use foreskin_map::belts;
use foreskin_map::plan::{BlockId, PlanId, is_crafter, is_plannable};
use foreskin_map::snapshot::MapSnapshot;
use foreskin_map::view::NameKind;
use foreskin_template::Library;

use super::{Edit, Planner, Tool, belt, inserters};
use crate::map::hover::display_name;

pub const PANEL_WIDTH: f32 = 240.0;
/// The prototype type of belts, which are drawn by dragging.
const BELT: &str = "transport-belt";
const ICON: f32 = 16.0;

/// A planned machine whose recipe is to be chosen.
#[derive(Debug, Clone, PartialEq)]
pub struct RecipeRequest {
    pub surface: String,
    pub id: PlanId,
    /// The entity prototype.
    pub machine: String,
    /// Where on the screen the chooser opens.
    pub anchor: Pos2,
}

#[derive(Default)]
pub struct PanelOutput {
    pub changed: bool,
    pub recipe: Option<RecipeRequest>,
    /// A block that wants a graph node: its surface and id.
    pub create_node: Option<(String, BlockId)>,
}

/// `assembling-machine` as `Assembling machine`.
fn group_title(kind: &str) -> String {
    let mut title = kind.replace('-', " ");
    if let Some(first) = title.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    title
}

/// The buildable entities matching `search`, by type: display name and internal name.
pub(super) fn build_list(
    snapshot: &MapSnapshot,
    data: Option<&DataCache>,
    search: &str,
) -> BTreeMap<String, Vec<(String, String)>> {
    let search = search.to_lowercase();
    let mut groups: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for prototype in snapshot.prototypes().iter().filter(|p| is_plannable(&p.kind)) {
        let named = |data: &DataCache| display_name(data, NameKind::Entity, &prototype.name);
        let shown = data.and_then(named).unwrap_or_else(|| prototype.name.clone());
        let shown = if prototype.kind == BELT {
            belts::label(&shown, prototype)
        } else {
            shown
        };
        if shown.to_lowercase().contains(&search) || prototype.name.contains(&search) {
            let group = groups.entry(group_title(&prototype.kind)).or_default();
            group.push((shown, prototype.name.clone()));
        }
    }
    for group in groups.values_mut() {
        group.sort();
    }
    groups
}

/// Whether the preset has recipes for this machine.
fn has_recipes(data: Option<&DataCache>, machine: &str) -> bool {
    let recipes = data.and_then(|data| {
        let &id = data.assemblers().get(machine)?;
        Some(!data[id].assembler()?.recipes.is_empty())
    });
    recipes.unwrap_or(false)
}

/// Group, ungroup and "Create graph node" for the selection.
fn block_buttons(
    planner: &mut Planner,
    ui: &mut egui::Ui,
    edit: &mut Edit<'_>,
    data: Option<&DataCache>,
    out: &mut PanelOutput,
) {
    if planner.selection.is_empty() || planner.no_blocks {
        return;
    }
    let blocks = planner.selected_blocks(edit.plan);
    ui.horizontal(|ui| {
        if ui.button("Group into block").on_hover_text("Ctrl+G").clicked() {
            out.changed |= planner.group(edit, data);
        }
        let ungroup = ui.add_enabled(!blocks.is_empty(), egui::Button::new("Ungroup"));
        if ungroup.on_hover_text("Ctrl+Shift+G").clicked() {
            out.changed |= planner.ungroup(edit);
        }
    });
    if let [id] = blocks[..] {
        let block = edit.plan.block(edit.site.surface, id);
        let linked = block.is_some_and(|block| block.graph_node.is_some());
        let create = ui.add_enabled(!linked, egui::Button::new("Create graph node"));
        if create.clicked() {
            out.create_node = Some((edit.site.surface.to_string(), id));
        }
    }
    ui.separator();
}

/// What is selected, and what can be done to it.
fn selection(planner: &mut Planner, ui: &mut egui::Ui, edit: &mut Edit<'_>, data: Option<&DataCache>) -> PanelOutput {
    let mut output = PanelOutput::default();
    block_buttons(planner, ui, edit, data, &mut output);
    let [id] = planner.selection[..] else {
        if !planner.selection.is_empty() {
            ui.label(format!("{} buildings selected", planner.selection.len()));
            ui.separator();
        }
        return output;
    };
    let Some(entity) = edit.plan.entity(edit.site.surface, id) else {
        return output;
    };
    let (name, recipe) = (entity.name.clone(), entity.recipe.clone());
    let display = |kind: NameKind, internal: &str| {
        let known = data.and_then(|data| display_name(data, kind, internal));
        known.unwrap_or_else(|| internal.to_string())
    };
    ui.strong(display(NameKind::Entity, &name));
    if edit.site.kind(&name).is_some_and(is_crafter) {
        let set = recipe.as_deref().map(|recipe| display(NameKind::Recipe, recipe));
        ui.label(format!("Recipe: {}", set.as_deref().unwrap_or("none")));
        ui.horizontal(|ui| {
            let choose = ui.add_enabled(has_recipes(data, &name), egui::Button::new("Recipe..."));
            if choose.clicked() {
                output.recipe = Some(RecipeRequest {
                    surface: edit.site.surface.to_string(),
                    id,
                    machine: name.clone(),
                    anchor: choose.rect.right_top(),
                });
            }
            choose.on_disabled_hover_text("The preset has no recipes for this machine");
            if ui.add_enabled(recipe.is_some(), egui::Button::new("Clear")).clicked() {
                let result = edit.apply(|plan, site| plan.set_recipe(site.surface, id, None));
                output.changed = planner.report(result).is_some();
            }
        });
    }
    if inserters::prototype(edit.site, &name).is_some() {
        output.changed |= inserters::inserter_inspector(planner, ui, edit, id);
    } else if belt::has_settings(edit.plan, edit.site.surface, id) {
        output.changed |= belt::inspector(planner, ui, edit, data, id);
    }
    ui.separator();
    output
}

pub fn show(
    planner: &mut Planner,
    ui: &mut egui::Ui,
    edit: &mut Edit<'_>,
    snapshot: &MapSnapshot,
    data: Option<&DataCache>,
    library: &Library,
) -> PanelOutput {
    ui.heading("Build");
    let decon = ui.selectable_label(planner.holds_decon(), "Deconstruction planner");
    if decon.on_hover_text("Alt+D").clicked() {
        planner.toggle_decon();
    }
    let mut output = PanelOutput::default();
    planner.history_step(edit, |planner, edit| {
        output = selection(planner, ui, edit, data);
        output.changed
    });
    if !planner.no_blocks {
        super::template_tool::save_section(planner, ui, library, snapshot);
        super::template_tool::section(planner, ui, library, data);
    }
    let search = egui::TextEdit::singleline(&mut planner.search).hint_text("Search");
    ui.add(search.desired_width(f32::INFINITY));
    let groups = build_list(snapshot, data, &planner.search);
    let searching = !planner.search.is_empty();
    let held = match &planner.tool {
        Tool::Place { name, .. } | Tool::Belt { name, .. } => Some(name.clone()),
        Tool::Select | Tool::Decon | Tool::PlaceBlock(_) | Tool::PlaceTemplate(_) | Tool::Paste(_) => None,
    };
    let mut picked = None;
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        for (title, entries) in &groups {
            egui::CollapsingHeader::new(title)
                .id_salt(("map-build", title))
                .open(searching.then_some(true))
                .show(ui, |ui| {
                    for (shown, name) in entries {
                        ui.horizontal(|ui| {
                            let icon = data.and_then(|data| planner.icons.get(ui.ctx(), data, name));
                            match icon {
                                Some(icon) => {
                                    ui.image((icon, vec2(ICON, ICON)));
                                }
                                None => ui.add_space(ICON),
                            }
                            let armed = held.as_deref() == Some(name.as_str());
                            if ui.selectable_label(armed, shown).clicked() {
                                picked = Some(name.clone());
                            }
                        });
                    }
                });
        }
    });
    if let Some(name) = picked {
        let prototype = snapshot.prototype_id(&name).and_then(|id| snapshot.prototype(id));
        if prototype.is_some_and(|prototype| prototype.kind == BELT) {
            planner.arm_belt(&name);
        } else {
            planner.arm(&name);
        }
    }
    output
}
