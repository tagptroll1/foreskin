//! Copy and paste. A copy travels as text through the system clipboard, so it can be pasted
//! into another plan.

use serde::{Deserialize, Serialize};

use super::commands::NewEntity;
use super::model::{Plan, PlanDirection, PlanId};
use super::rules::{PlanError, Site};
use super::settings::Settings;
use crate::geometry::TilePosition;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Copied {
    name: String,
    size: (u32, u32),
    /// From the top left tile of everything copied.
    offset: TilePosition,
    direction: PlanDirection,
    #[serde(default)]
    recipe: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    settings: Option<Settings>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clipboard {
    #[serde(rename = "foreskin_plan")]
    version: u32,
    entries: Vec<Copied>,
}

impl Clipboard {
    /// `None` if `ids` names nothing.
    pub fn copy(plan: &Plan, surface: &str, ids: &[PlanId]) -> Option<Self> {
        let selected = plan.selected(surface, ids);
        let left = selected.iter().map(|e| e.position.x).min()?;
        let top = selected.iter().map(|e| e.position.y).min()?;
        let entries = selected
            .into_iter()
            .map(|entity| Copied {
                offset: TilePosition::new(entity.position.x - left, entity.position.y - top),
                name: entity.name,
                size: entity.size,
                direction: entity.direction,
                recipe: entity.recipe,
                settings: entity.settings,
            })
            .collect();
        Some(Self { version: 1, entries })
    }

    pub fn to_text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// `None` for text that is not a copy of a plan.
    pub fn from_text(text: &str) -> Option<Self> {
        let found: Self = serde_json::from_str(text).ok()?;
        (found.version == 1).then_some(found)
    }

    /// The entries as they would be pasted with their top left tile at `at`.
    pub fn at(&self, at: TilePosition) -> Vec<NewEntity> {
        self.entries
            .iter()
            .map(|entry| {
                let x = at.x.saturating_add(entry.offset.x);
                let y = at.y.saturating_add(entry.offset.y);
                NewEntity {
                    name: entry.name.clone(),
                    size: entry.size,
                    position: TilePosition::new(x, y),
                    direction: entry.direction,
                    recipe: entry.recipe.clone(),
                    settings: entry.settings.clone(),
                }
            })
            .collect()
    }
}

impl Plan {
    /// Adds a copy with its top left tile at `at`, all of it or nothing.
    pub fn paste(&mut self, site: Site<'_>, copy: &Clipboard, at: TilePosition) -> Result<Vec<PlanId>, PlanError> {
        self.add(site, &copy.at(at))
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::{at, map, new_entity};
    use super::*;

    #[test]
    fn pastes_with_the_relative_positions() {
        let snapshot = map();
        let site = Site {
            surface: "nauvis",
            map: Some(&snapshot),
        };
        let mut plan = Plan::default();
        let mut machine = new_entity("assembler", at(2, 1));
        machine.recipe = Some("iron-gear-wheel".into());
        let a = plan.place(site, machine).unwrap();
        let b = plan.place(site, new_entity("belt", at(0, 2))).unwrap();

        let copy = Clipboard::copy(&plan, "nauvis", &[b, a]).unwrap();
        let copy = Clipboard::from_text(&copy.to_text()).unwrap();
        let pasted = plan.paste(site, &copy, at(12, 3)).unwrap();
        assert_eq!(pasted, [PlanId(3), PlanId(4)]);
        let machine = plan.entity("nauvis", PlanId(3)).unwrap();
        assert_eq!(machine.position, at(14, 3));
        assert_eq!(machine.recipe.as_deref(), Some("iron-gear-wheel"));
        assert_eq!(plan.entity("nauvis", PlanId(4)).unwrap().position, at(12, 4));

        // The belt would fit, the assembler would not: neither is pasted.
        let before = plan.clone();
        let error = plan.paste(site, &copy, at(6, -5)).unwrap_err();
        assert_eq!(error.to_string(), "Blocked by stone-furnace at 10, -4");
        assert_eq!(plan, before);
    }

    #[test]
    fn nothing_and_foreign_text() {
        assert_eq!(Clipboard::copy(&Plan::default(), "nauvis", &[PlanId(1)]), None);
        assert_eq!(Clipboard::from_text("{\"nodes\": []}"), None);
        assert_eq!(Clipboard::from_text("hello"), None);
    }
}
