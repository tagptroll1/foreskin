//! Comparing two presets (`PresetComparatorForm`). The diff itself is `foreskin_data::compare`.

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

use eframe::egui;
use eframe::egui::Color32;
use foreskin_data::compare::{Category, Comparison, Entry, Filter, Match, compare_presets};
use foreskin_data::load::{LoadOptions, Preset, load_preset};

const SIZE: egui::Vec2 = egui::vec2(1000.0, 700.0);
const KHAKI: Color32 = Color32::from_rgb(240, 230, 140);
const PINK: Color32 = Color32::from_rgb(255, 192, 203);
const DARK_RED: Color32 = Color32::from_rgb(139, 0, 0);
const WHITE_ROW: Color32 = Color32::WHITE;

enum Stage {
    /// Choosing the presets.
    Selecting,
    /// Reading both presets, on a thread as it is slow.
    Loading(Receiver<Result<Comparison, String>>),
    Comparing(Box<Comparison>),
}

pub struct CompareWindow {
    presets: Vec<Preset>,
    left: usize,
    right: usize,
    stage: Stage,
    tab: Category,
    filter: Filter,
    error: Option<String>,
}

/// The settings window offers the comparison from two presets on.
pub fn can_compare(presets: &[Preset]) -> bool {
    presets.len() >= 2
}

/// Reads both presets and compares them. Icons are not needed, only the data.
fn read_and_compare(left: &Preset, right: &Preset) -> Result<Comparison, String> {
    let options = LoadOptions {
        load_icons: false,
        filter_recipes: true,
    };
    let left = load_preset(left, options, |_, _| {}).map_err(|e| e.to_string())?;
    let right = load_preset(right, options, |_, _| {}).map_err(|e| e.to_string())?;
    Ok(compare_presets(&left, &right))
}

fn row_color(status: Match) -> Color32 {
    match status {
        Match::Equal => WHITE_ROW,
        Match::Similar => KHAKI,
        Match::Different => PINK,
    }
}

fn entry_text(entry: &Entry, background: Option<Color32>) -> egui::RichText {
    let mut text = egui::RichText::new(&entry.friendly_name);
    if !entry.available {
        text = text.italics().color(DARK_RED);
    } else if background.is_some() {
        text = text.color(Color32::BLACK);
    }
    match background {
        Some(color) => text.background_color(color),
        None => text,
    }
}

impl CompareWindow {
    /// `None` when there are fewer than two presets (C# closes the form).
    pub fn open(mut presets: Vec<Preset>) -> Option<Self> {
        if !can_compare(&presets) {
            return None;
        }
        presets.sort_by(|a, b| a.name.cmp(&b.name));
        Some(Self {
            presets,
            left: 0,
            right: 1,
            stage: Stage::Selecting,
            tab: Category::Mods,
            filter: Filter::default(),
            error: None,
        })
    }

    fn start(&mut self, ctx: &egui::Context) {
        let (left, right) = (self.presets[self.left].clone(), self.presets[self.right].clone());
        let (sender, receiver) = channel();
        let ctx = ctx.clone();
        thread::spawn(move || {
            // A send only fails when the window is gone.
            let _ = sender.send(read_and_compare(&left, &right));
            ctx.request_repaint();
        });
        self.error = None;
        self.stage = Stage::Loading(receiver);
    }

    fn poll(&mut self) {
        let Stage::Loading(receiver) = &self.stage else {
            return;
        };
        match receiver.try_recv() {
            Ok(Ok(comparison)) => self.stage = Stage::Comparing(Box::new(comparison)),
            Ok(Err(error)) => self.fail(error),
            Err(TryRecvError::Disconnected) => self.fail("The presets could not be read.".to_string()),
            Err(TryRecvError::Empty) => {}
        }
    }

    fn fail(&mut self, error: String) {
        self.error = Some(error);
        self.stage = Stage::Selecting;
    }

    /// Shows the window; true when it was closed.
    pub fn show(&mut self, ctx: &egui::Context) -> bool {
        self.poll();
        let mut close = false;
        let response = egui::Modal::new(egui::Id::unique("preset-comparer")).show(ctx, |ui| {
            ui.set_min_size(SIZE);
            ui.set_max_size(SIZE);
            ui.strong("Preset Comparer");
            self.selection(ui, ctx);
            ui.separator();
            if let Stage::Comparing(_) = self.stage {
                self.comparison(ui);
            } else {
                ui.add_space(SIZE.y - 200.0);
            }
            ui.separator();
            close = ui.button("Close").clicked();
        });
        close || response.should_close()
    }

    fn selection(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let selecting = matches!(self.stage, Stage::Selecting);
        ui.group(|ui| {
            ui.set_width(ui.available_width());
            ui.label("Preset Selection");
            ui.horizontal(|ui| {
                ui.add_enabled_ui(selecting, |ui| {
                    self.combo(ui, "compare-left", true);
                    ui.label("<-- vs -->");
                    self.combo(ui, "compare-right", false);
                });
            });
            let same = self.left == self.right;
            let label = match &self.stage {
                Stage::Selecting if same => "Cant Compare Preset To Itself",
                Stage::Selecting => "Read Presets And Compare",
                Stage::Loading(_) => "Reading Presets...",
                Stage::Comparing(_) => "Select Other Presets",
            };
            let enabled = !matches!(self.stage, Stage::Loading(_)) && !(selecting && same);
            if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                if selecting {
                    self.start(ctx);
                } else {
                    self.stage = Stage::Selecting;
                }
            }
            if let Some(error) = &self.error {
                ui.colored_label(DARK_RED, error);
            }
        });
    }

    fn combo(&mut self, ui: &mut egui::Ui, id: &str, is_left: bool) {
        let current = if is_left { self.left } else { self.right };
        egui::ComboBox::from_id_salt(id)
            .selected_text(&self.presets[current].name)
            .show_ui(ui, |ui| {
                for (index, preset) in self.presets.iter().enumerate() {
                    let target = if is_left { &mut self.left } else { &mut self.right };
                    ui.selectable_value(target, index, &preset.name);
                }
            });
    }

    fn comparison(&mut self, ui: &mut egui::Ui) {
        let Stage::Comparing(comparison) = &self.stage else {
            return;
        };
        ui.horizontal(|ui| {
            for category in Category::ALL {
                ui.selectable_value(&mut self.tab, category, category.title());
            }
        });
        ui.horizontal(|ui| {
            ui.label("Filter:");
            ui.text_edit_singleline(&mut self.filter.text);
            ui.checkbox(&mut self.filter.hide_equal, "Hide Equal");
            ui.checkbox(&mut self.filter.hide_similar, "Hide Similar");
            ui.checkbox(&mut self.filter.show_unavailable, "Show Unavailables");
        });
        let shown = self.filter.apply(comparison.section(self.tab));
        let height = ui.available_height() - 40.0;
        ui.columns(3, |columns| {
            columns[0].strong("Left Preset Exclusive:");
            list(&mut columns[0], "compare-left-only", height, &shown.left_only);
            columns[1].strong("Both Presets:");
            egui::ScrollArea::vertical()
                .id_salt("compare-both")
                .max_height(height)
                .auto_shrink(false)
                .show(&mut columns[1], |ui| {
                    egui::Grid::new("compare-both-rows").num_columns(2).show(ui, |ui| {
                        for pair in &shown.both {
                            let color = Some(row_color(pair.status));
                            let tip = format!("{}\n\n{}", pair.left.details, pair.right.details);
                            for entry in [&pair.left, &pair.right] {
                                let label = ui.label(entry_text(entry, color));
                                if !tip.trim().is_empty() {
                                    label.on_hover_text(&tip);
                                }
                            }
                            ui.end_row();
                        }
                    });
                });
            columns[2].strong("Right Preset Exclusive:");
            list(&mut columns[2], "compare-right-only", height, &shown.right_only);
        });
    }
}

fn list(ui: &mut egui::Ui, id: &str, height: f32, entries: &[&Entry]) {
    egui::ScrollArea::vertical()
        .id_salt(id)
        .max_height(height)
        .auto_shrink(false)
        .show(ui, |ui| {
            for entry in entries {
                let label = ui.label(entry_text(entry, None));
                if !entry.details.is_empty() {
                    label.on_hover_text(&entry.details);
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn presets(count: usize) -> Vec<Preset> {
        (0..count).map(|i| Preset::new(format!("p{i}"), "/presets")).collect()
    }

    #[test]
    fn comparing_needs_two_presets() {
        assert!(!can_compare(&presets(0)));
        assert!(!can_compare(&presets(1)));
        assert!(can_compare(&presets(2)));
        assert!(CompareWindow::open(presets(1)).is_none());
    }

    #[test]
    fn the_window_starts_with_the_first_two_presets_sorted() {
        let mut list = presets(3);
        list.reverse();
        let window = CompareWindow::open(list).unwrap();
        assert_eq!(window.presets[window.left].name, "p0");
        assert_eq!(window.presets[window.right].name, "p1");
    }

    #[test]
    fn row_colors_follow_the_match() {
        assert_eq!(row_color(Match::Equal), Color32::WHITE);
        assert_eq!(row_color(Match::Similar), KHAKI);
        assert_eq!(row_color(Match::Different), PINK);
    }
}
