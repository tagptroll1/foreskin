//! The "Segment" section of the Templates panel: the numbers of the template being edited,
//! worked out again only when the content or the repeat changed.

use eframe::egui::{self, Color32, RichText};
use foreskin_map::plan::PlannedEntity;
use foreskin_template::{Repeat, Stats, StatsError, Template};

use super::overlay::Overlay;

const ALERT: Color32 = Color32::from_rgb(230, 80, 80);
const UNKNOWN_HOVER: &str = "Not on the loaded map's prototypes";

/// One line of the section.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub text: String,
    /// Drawn in red.
    pub alert: bool,
    pub hover: Option<&'static str>,
}

impl Line {
    fn plain(text: String) -> Self {
        Self {
            text,
            alert: false,
            hover: None,
        }
    }
}

/// The lines for `result`; `machine` is the name of the one machine prototype of all crafters.
pub fn lines(result: &Result<Stats, StatsError>, repeats: bool, machine: Option<&str>) -> Vec<Line> {
    let stats = match result {
        Ok(stats) => stats,
        Err(error) => {
            return vec![Line {
                text: error.to_string(),
                alert: true,
                hover: None,
            }];
        }
    };
    let label = machine.unwrap_or("Crafting machines");
    let mut lines = vec![
        Line::plain(format!("{label}: {}", stats.crafters)),
        Line::plain(format!(
            "Beacons: {} ({:.2} per machine)",
            stats.beacons, stats.beacons_per_crafter
        )),
        Line::plain(format!(
            "Beacons reaching each machine: {:.2} (min {}, max {})",
            stats.reach_avg, stats.reach_min, stats.reach_max
        )),
        Line::plain(format!("Poles: {}", stats.poles)),
        Line {
            text: format!("Unpowered: {}", stats.unpowered.len()),
            alert: !stats.unpowered.is_empty(),
            hover: None,
        },
    ];
    let (name, yes) = if repeats {
        ("Poles reach next segment", stats.poles_connected)
    } else {
        ("Poles connected", stats.poles_connected)
    };
    lines.push(Line {
        text: format!("{name}: {}", if yes { "yes" } else { "no" }),
        alert: !yes,
        hover: None,
    });
    if stats.unknown > 0 {
        lines.push(Line {
            text: format!("Unknown buildings: {}", stats.unknown),
            alert: false,
            hover: Some(UNKNOWN_HOVER),
        });
    }
    lines
}

/// What the stats were computed from.
#[derive(Debug, Clone, PartialEq)]
struct Key {
    entities: Vec<PlannedEntity>,
    repeat: Option<Repeat>,
}

/// The last result with the content it belongs to.
#[derive(Default)]
pub struct StatsCache {
    key: Option<Key>,
    pub result: Option<Result<Stats, StatsError>>,
    pub overlay: Overlay,
    /// How often the stats were worked out.
    pub computed: u32,
}

/// Whether the stats of `entities` and `repeat` must be worked out again.
pub fn needs_update(
    last: Option<(&[PlannedEntity], Option<Repeat>)>,
    entities: &[PlannedEntity],
    repeat: Option<Repeat>,
) -> bool {
    last != Some((entities, repeat))
}

impl StatsCache {
    /// Works the stats out if `entities` or `repeat` differ from the last time; `build` makes the
    /// template, as saving does. Whether it did.
    pub fn update(
        &mut self,
        entities: &[PlannedEntity],
        repeat: Option<Repeat>,
        build: impl FnOnce() -> Template,
    ) -> bool {
        let last = self.key.as_ref().map(|key| (key.entities.as_slice(), key.repeat));
        if !needs_update(last, entities, repeat) {
            return false;
        }
        let template = build();
        let result = template.stats();
        self.overlay = match &result {
            Ok(stats) => Overlay::build(&template, stats),
            Err(_) => Overlay::default(),
        };
        self.result = Some(result);
        self.key = Some(Key {
            entities: entities.to_vec(),
            repeat,
        });
        self.computed += 1;
        true
    }
}

/// Draws `lines` one under the other.
pub fn show(ui: &mut egui::Ui, lines: &[Line]) {
    for line in lines {
        let mut text = RichText::new(&line.text);
        if line.alert {
            text = text.color(ALERT);
        }
        let response = ui.label(text);
        if let Some(hover) = line.hover {
            response.on_hover_text(hover);
        }
    }
}

#[cfg(test)]
mod tests;
