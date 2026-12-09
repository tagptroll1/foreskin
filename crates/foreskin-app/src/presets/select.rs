//! Choosing a preset for a graph that was saved with another one (`PresetSelectionForm`,
//! `ProductionGraphViewer.ResolveChosenPresetAsync`).

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

use eframe::egui;
use foreskin_data::load::{Preset, test_preset};
use foreskin_data::model::{NameMap, PresetErrorPackage};
use foreskin_graph::save::ViewerDocument;

/// What to do with a graph file once its presets have been compared.
#[derive(Debug, Clone)]
pub enum Resolution {
    /// The preset the graph was saved with matches, or the only choice there is.
    Use(Preset),
    /// Nothing matches exactly: the user picks, least severe first.
    Choose(Vec<PresetErrorPackage>),
    /// There is no preset at all.
    NoPresets,
}

/// Tests one preset against the graph file; an error when the preset cannot be read.
pub fn test_document(preset: &Preset, saved: &ViewerDocument) -> Result<PresetErrorPackage, String> {
    let mut mods = NameMap::default();
    for (name, version) in &saved.included_mods {
        mods.insert(name.clone(), version.clone());
    }
    let qualities: Vec<String> = saved.graph.included_qualities.iter().map(|q| q.0.clone()).collect();
    test_preset(
        preset,
        &mods,
        &saved.graph.included_items,
        &qualities,
        &saved.graph.included_recipes,
        &saved.graph.included_plant_processes,
    )
    .map_err(|error| error.to_string())
}

/// The decision of `ResolveChosenPresetAsync` for `saved_name`, with `test` comparing a preset
/// to the graph. The preset the graph was saved with is used if it has no errors; otherwise
/// every preset is compared (that one included) and the user chooses.
pub fn resolve_with(
    presets: &[Preset],
    saved_name: Option<&str>,
    mut test: impl FnMut(&Preset) -> Option<PresetErrorPackage>,
) -> Resolution {
    if presets.is_empty() {
        return Resolution::NoPresets;
    }
    let mut errors = Vec::new();
    let mut skipped = None;
    if let Some(saved) = saved_name.and_then(|name| presets.iter().find(|p| p.name == name)) {
        match test(saved) {
            Some(found) if found.error_count() == 0 => return Resolution::Use(saved.clone()),
            Some(found) => errors.push(found),
            None => {}
        }
        skipped = Some(saved);
    }
    for preset in presets.iter().filter(|p| skipped != Some(*p)) {
        errors.extend(test(preset));
    }
    sort_by_severity(&mut errors);
    Resolution::Choose(errors)
}

/// `PresetErrorPackage.CompareTo`; equal ones keep their order.
pub fn sort_by_severity(errors: &mut [PresetErrorPackage]) {
    errors.sort_by(PresetErrorPackage::compare_severity);
}

/// Compares the presets with a graph file.
pub fn resolve(presets: &[Preset], saved: &ViewerDocument) -> Resolution {
    resolve_with(
        presets,
        saved.saved_preset_name.as_deref(),
        |preset| match test_document(preset, saved) {
            Ok(errors) => Some(errors),
            Err(error) => {
                log::error!("Could not compare preset '{}': {error}", preset.name);
                None
            }
        },
    )
}

/// The message when the graph's own preset replaces the current one.
pub fn switched_message(previous: &str, new: &str) -> String {
    format!("Loaded graph uses a different Preset.\nPreset switched from \"{previous}\" to \"{new}\"")
}

/// A running comparison, on its own thread as it reads every preset.
pub struct Comparison {
    result: Receiver<Resolution>,
}

impl Comparison {
    pub fn start(presets: Vec<Preset>, saved: ViewerDocument, wake: impl Fn() + Send + 'static) -> Self {
        let (sender, result) = channel();
        thread::spawn(move || {
            // A send only fails when the app is gone.
            let _ = sender.send(resolve(&presets, &saved));
            wake();
        });
        Self { result }
    }

    pub fn poll(&mut self) -> Option<Resolution> {
        match self.result.try_recv() {
            Ok(resolution) => Some(resolution),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Resolution::NoPresets),
        }
    }
}

/// `x / total` as the list shows it (`ToString("%00")`): a percent sign, then the percentage
/// in at least two digits. An empty requirement is a division by zero in C#, shown as "NaN".
/// `correct` is signed: added mods are not part of the required ones, so the mods share can go
/// negative, shown the .NET way ("-%200").
pub fn percent_text(correct: i64, total: usize) -> String {
    if total == 0 {
        return "NaN".into();
    }
    let fraction = correct as f32 / total as f32;
    let percent = (fraction * 100.0).round() as i64;
    let sign = if percent < 0 { "-" } else { "" };
    format!("{sign}%{:02}", percent.abs())
}

fn correct(required: &[String], wrong: usize) -> usize {
    required.len().saturating_sub(wrong)
}

/// Mods, items and recipes compatibility texts of a row.
pub fn compatibility(errors: &PresetErrorPackage) -> [String; 3] {
    let wrong_mods = errors.missing_mods.len() + errors.wrong_version_mods.len() + errors.added_mods.len();
    let wrong_recipes = errors.missing_recipes.len() + errors.incorrect_recipes.len();
    let mods = errors.required_mods.len() as i64 - wrong_mods as i64;
    let items = correct(&errors.required_items, errors.missing_items.len()) as i64;
    let recipes = correct(&errors.required_recipes, wrong_recipes) as i64;
    [
        percent_text(mods, errors.required_mods.len()),
        percent_text(items, errors.required_items.len()),
        percent_text(recipes, errors.required_recipes.len()),
    ]
}

/// The tooltip of a row.
pub fn details(errors: &PresetErrorPackage) -> String {
    let missing_mods = errors.missing_mods.len();
    let extra_mods = errors.added_mods.len();
    let wrong_mods = errors.wrong_version_mods.len();
    let missing_items = errors.missing_items.len();
    let missing_recipes = errors.missing_recipes.len();
    let wrong_recipes = errors.incorrect_recipes.len();
    let mods = correct(&errors.required_mods, missing_mods + wrong_mods);
    let items = correct(&errors.required_items, missing_items);
    let recipes = correct(&errors.required_recipes, missing_recipes + wrong_recipes);
    let lines = [
        "Mods:".to_string(),
        format!("     ({mods}) Correct"),
        format!("     ({missing_mods}) Missing"),
        format!("     ({extra_mods}) Extra"),
        format!("     ({wrong_mods}) Wrong Version"),
        "Items:".to_string(),
        format!("     ({items}) Correct"),
        format!("     ({missing_items}) Missing"),
        "Recipes:".to_string(),
        format!("     ({recipes}) Correct"),
        format!("     ({missing_recipes}) Missing"),
        format!("     ({wrong_recipes}) Incorrect"),
    ];
    lines.join("\n")
}

/// How the window was closed.
pub enum SelectOutcome {
    /// The name of the chosen preset.
    Chosen(String),
    /// "Dont Load".
    Cancel,
}

/// The preset selection window.
pub struct SelectWindow {
    errors: Vec<PresetErrorPackage>,
    selected: Option<usize>,
}

impl SelectWindow {
    pub fn new(mut errors: Vec<PresetErrorPackage>) -> Self {
        sort_by_severity(&mut errors);
        Self { errors, selected: None }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Option<SelectOutcome> {
        let response = egui::Modal::new(egui::Id::unique("preset-selection")).show(ctx, |ui| {
            ui.set_width(520.0);
            ui.strong("Please select Preset");
            ui.label("No preset was found to match the saved graph exactly.");
            ui.label("Please select which preset you wish to use based on the given compatibility ratings.");
            ui.separator();
            let mut outcome = self.table(ui);
            ui.separator();
            ui.horizontal(|ui| {
                let chosen = self.selected.map(|i| self.errors[i].preset.name.clone());
                let load = ui.add_enabled(chosen.is_some(), egui::Button::new("Load with seleted preset"));
                if let (true, Some(preset)) = (load.clicked(), chosen) {
                    outcome = Some(SelectOutcome::Chosen(preset));
                }
                if ui.button("Dont Load").clicked() {
                    outcome = Some(SelectOutcome::Cancel);
                }
            });
            outcome
        });
        let cancelled = response.should_close().then_some(SelectOutcome::Cancel);
        response.inner.or(cancelled)
    }

    fn table(&mut self, ui: &mut egui::Ui) -> Option<SelectOutcome> {
        let mut outcome = None;
        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
            egui::Grid::new("preset-selection-rows").striped(true).show(ui, |ui| {
                for header in ["Preset", "Mods (%)", "Items (%)", "Recipes (%)"] {
                    ui.strong(header);
                }
                ui.end_row();
                for (index, errors) in self.errors.iter().enumerate() {
                    let [mods, items, recipes] = compatibility(errors);
                    let tip = details(errors);
                    let name = ui.selectable_label(self.selected == Some(index), &errors.preset.name);
                    let mut clicked = name.clicked();
                    let mut double = name.double_clicked();
                    name.on_hover_text(&tip);
                    for text in [mods, items, recipes] {
                        let cell = ui.add(egui::Label::new(text).sense(egui::Sense::click()));
                        clicked |= cell.clicked();
                        double |= cell.double_clicked();
                        cell.on_hover_text(&tip);
                    }
                    ui.end_row();
                    if clicked {
                        self.selected = Some(index);
                    }
                    if double {
                        outcome = Some(SelectOutcome::Chosen(errors.preset.name.clone()));
                    }
                }
            });
        });
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preset(name: &str) -> Preset {
        Preset::new(name, "/p")
    }

    fn package(name: &str, missing_mods: usize, added_mods: usize, missing_items: usize) -> PresetErrorPackage {
        let model = foreskin_data::model::Preset {
            name: name.into(),
            is_currently_selected: false,
            is_default_preset: false,
        };
        let mut errors = PresetErrorPackage::new(model);
        let names = |n: usize| (0..n).map(|i| format!("x{i}")).collect::<Vec<_>>();
        errors.missing_mods = names(missing_mods);
        errors.added_mods = names(added_mods);
        errors.missing_items = names(missing_items);
        errors
    }

    fn names(resolution: &Resolution) -> Vec<String> {
        match resolution {
            Resolution::Choose(errors) => errors.iter().map(|e| e.preset.name.clone()).collect(),
            Resolution::Use(preset) => vec![preset.name.clone()],
            Resolution::NoPresets => vec![],
        }
    }

    #[test]
    fn percent_text_follows_the_c_format() {
        assert_eq!(percent_text(1, 2), "%50");
        assert_eq!(percent_text(0, 5), "%00");
        assert_eq!(percent_text(5, 5), "%100");
        assert_eq!(percent_text(1, 8), "%13");
        assert_eq!(percent_text(0, 0), "NaN");
        assert_eq!(percent_text(-2, 1), "-%200");
    }

    #[test]
    fn more_added_mods_than_required_goes_negative() {
        let mut errors = package("a", 0, 3, 0);
        errors.required_mods = vec!["base".into()];
        let [mods, _, _] = compatibility(&errors);
        assert_eq!(mods, "-%200");
    }

    #[test]
    fn compatibility_counts_each_group() {
        let mut errors = package("a", 1, 1, 2);
        errors.required_mods = vec!["a".into(); 4];
        errors.required_items = vec!["i".into(); 8];
        let [mods, items, recipes] = compatibility(&errors);
        assert_eq!((mods.as_str(), items.as_str(), recipes.as_str()), ("%50", "%75", "NaN"));
        assert!(details(&errors).starts_with("Mods:\n     (3) Correct\n     (1) Missing\n     (1) Extra"));
    }

    #[test]
    fn the_saved_preset_wins_when_it_matches() {
        let presets = [preset("A"), preset("B")];
        let resolution = resolve_with(&presets, Some("B"), |p| Some(package(&p.name, 0, 0, 0)));
        assert_eq!(names(&resolution), ["B"]);
    }

    #[test]
    fn a_failing_saved_preset_leads_to_a_list_ordered_by_severity() {
        let presets = [preset("A"), preset("B"), preset("C")];
        let mut tested = Vec::new();
        let resolution = resolve_with(&presets, Some("B"), |p| {
            tested.push(p.name.clone());
            Some(match p.name.as_str() {
                "A" => package("A", 0, 2, 0),
                "B" => package("B", 1, 0, 0),
                _ => package("C", 0, 1, 5),
            })
        });
        // The saved one is tested once; missing mods weigh more than added mods and objects.
        assert_eq!(tested, ["B", "A", "C"]);
        assert_eq!(names(&resolution), ["C", "A", "B"]);
    }

    #[test]
    fn unreadable_presets_are_left_out_and_no_presets_is_reported() {
        let presets = [preset("A"), preset("B")];
        let resolution = resolve_with(&presets, None, |p| (p.name == "B").then(|| package("B", 0, 0, 1)));
        assert_eq!(names(&resolution), ["B"]);
        assert!(matches!(resolve_with(&[], None, |_| None), Resolution::NoPresets));
    }

    #[test]
    fn a_graph_without_a_known_preset_asks_even_when_one_matches() {
        let presets = [preset("A")];
        let resolution = resolve_with(&presets, Some("Gone"), |p| Some(package(&p.name, 0, 0, 0)));
        assert!(matches!(resolution, Resolution::Choose(ref e) if e.len() == 1));
    }

    #[test]
    fn switch_message_text() {
        assert_eq!(
            switched_message("Old", "New"),
            "Loaded graph uses a different Preset.\nPreset switched from \"Old\" to \"New\"",
        );
    }
}
