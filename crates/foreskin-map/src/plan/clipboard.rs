//! Copy and paste. A copy travels as text through the system clipboard, so it can be pasted
//! into another plan.

use serde::{Deserialize, Serialize};

use super::commands::NewEntity;
use super::footprint::turned_size;
use super::model::{Plan, PlanDirection, PlanId};
use super::rules::{PlanError, Site};
use super::settings::{Priority, Settings};
use crate::geometry::TilePosition;

/// A flip swaps the sides of a splitter's priorities.
fn mirror_settings(settings: &mut Option<Settings>) {
    let swap = |side: &mut Priority| {
        *side = match side {
            Priority::Left => Priority::Right,
            Priority::Right => Priority::Left,
            Priority::None => Priority::None,
        };
    };
    if let Some(Settings::Splitter {
        input_priority,
        output_priority,
        ..
    }) = settings
    {
        swap(input_priority);
        swap(output_priority);
    }
}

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

    /// A copy made of loose entities, so a template in hand turns and flips by the same rules.
    /// Offsets are from the top left tile of all of them; `None` if there are none.
    pub fn from_entries(entries: &[NewEntity]) -> Option<Self> {
        let left = entries.iter().map(|e| e.position.x).min()?;
        let top = entries.iter().map(|e| e.position.y).min()?;
        let entries = entries
            .iter()
            .map(|entity| Copied {
                offset: TilePosition::new(entity.position.x - left, entity.position.y - top),
                name: entity.name.clone(),
                size: entity.size,
                direction: entity.direction,
                recipe: entity.recipe.clone(),
                settings: entity.settings.clone(),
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

    /// Width and height in tiles of the box around everything copied.
    pub fn extent(&self) -> (i32, i32) {
        let reach = |along: fn(&Copied) -> (i32, u32)| {
            let far = self.entries.iter().map(|entry| {
                let (at, side) = along(entry);
                at.saturating_add(side as i32)
            });
            far.max().unwrap_or(0)
        };
        let width = reach(|e| (e.offset.x, turned_size(e.size, e.direction).0));
        let height = reach(|e| (e.offset.y, turned_size(e.size, e.direction).1));
        (width, height)
    }

    /// The top left tile that puts the centre of the copy on `tile`.
    pub fn centred_on(&self, tile: TilePosition) -> TilePosition {
        let (width, height) = self.extent();
        TilePosition::new(tile.x.saturating_sub(width / 2), tile.y.saturating_sub(height / 2))
    }

    /// A quarter turn clockwise about the centre. Each entry turns with it, so its footprint
    /// swaps width and height if it is not square.
    pub fn rotated(&self) -> Self {
        let (_, height) = self.extent();
        self.mapped(|entry| {
            let tall = turned_size(entry.size, entry.direction).1;
            entry.offset = TilePosition::new(height - entry.offset.y - tall as i32, entry.offset.x);
            entry.direction = entry.direction.turned();
        })
    }

    /// A quarter turn counter-clockwise.
    pub fn rotated_back(&self) -> Self {
        self.rotated().rotated().rotated()
    }

    /// Mirrored left to right: East and West swap, splitter sides swap.
    pub fn flipped_horizontally(&self) -> Self {
        let (extent, _) = self.extent();
        self.mapped(|entry| {
            let (width, _) = turned_size(entry.size, entry.direction);
            entry.offset.x = extent - entry.offset.x - width as i32;
            entry.direction = match entry.direction {
                PlanDirection::East => PlanDirection::West,
                PlanDirection::West => PlanDirection::East,
                other => other,
            };
            mirror_settings(&mut entry.settings);
        })
    }

    /// Mirrored top to bottom: North and South swap, splitter sides swap.
    pub fn flipped_vertically(&self) -> Self {
        let (_, extent) = self.extent();
        self.mapped(|entry| {
            let (_, height) = turned_size(entry.size, entry.direction);
            entry.offset.y = extent - entry.offset.y - height as i32;
            entry.direction = match entry.direction {
                PlanDirection::North => PlanDirection::South,
                PlanDirection::South => PlanDirection::North,
                other => other,
            };
            mirror_settings(&mut entry.settings);
        })
    }

    fn mapped(&self, change: impl FnMut(&mut Copied)) -> Self {
        let mut copy = self.clone();
        copy.entries.iter_mut().for_each(change);
        copy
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
    /// Adds a copy with the top left tile of its box at `at`, all of it or nothing.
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

    fn sample() -> Clipboard {
        let snapshot = map();
        let site = Site {
            surface: "nauvis",
            map: Some(&snapshot),
        };
        let mut plan = Plan::default();
        let mut splitter = new_entity("splitter", at(0, 3));
        splitter.settings = Some(Settings::Splitter {
            input_priority: Priority::Left,
            output_priority: Priority::None,
            filter: None,
        });
        let mut belt = new_entity("belt", at(3, 0));
        belt.direction = PlanDirection::East;
        let ids = [
            plan.place(site, new_entity("assembler", at(0, 0))).unwrap(),
            plan.place(site, splitter).unwrap(),
            plan.place(site, belt).unwrap(),
        ];
        Clipboard::copy(&plan, "nauvis", &ids).unwrap()
    }

    #[test]
    fn four_turns_and_two_flips_are_identity() {
        let copy = sample();
        let turned = copy.rotated().rotated().rotated().rotated();
        assert_eq!(turned, copy);
        assert_eq!(copy.rotated().rotated_back(), copy);
        assert_eq!(copy.flipped_horizontally().flipped_horizontally(), copy);
        assert_eq!(copy.flipped_vertically().flipped_vertically(), copy);
        assert_ne!(copy.rotated(), copy);
        assert_eq!(copy.extent(), (4, 4));
        assert_eq!(copy.rotated().extent(), (4, 4));
    }

    #[test]
    fn a_turn_swaps_the_size_and_turns_belts() {
        let mut plan = Plan::default();
        let snapshot = map();
        let site = Site {
            surface: "nauvis",
            map: Some(&snapshot),
        };
        let mut splitter = new_entity("splitter", at(0, 0));
        splitter.settings = Some(Settings::splitter());
        let a = plan.place(site, splitter).unwrap();
        let copy = Clipboard::copy(&plan, "nauvis", &[a]).unwrap();
        assert_eq!(copy.extent(), (2, 1));
        let turned = copy.rotated();
        assert_eq!(turned.extent(), (1, 2));
        assert_eq!(turned.at(at(0, 0))[0].direction, PlanDirection::East);
        // A 2x1 entity facing east stands 1 wide and 2 tall: turning back makes it flat again.
        assert_eq!(turned.rotated_back().extent(), (2, 1));
    }

    #[test]
    fn flips_mirror_offsets_directions_and_priorities() {
        let copy = sample();
        let by_name = |copy: &Clipboard, name: &str| {
            let found = copy.at(at(0, 0)).into_iter().find(|e| e.name == name);
            found.unwrap()
        };

        let horizontal = copy.flipped_horizontally();
        let belt = by_name(&horizontal, "belt");
        assert_eq!((belt.position, belt.direction), (at(0, 0), PlanDirection::West));
        assert_eq!(by_name(&horizontal, "assembler").position, at(1, 0));
        let splitter = by_name(&horizontal, "splitter");
        assert_eq!(splitter.position, at(2, 3));
        assert_eq!(
            splitter.settings,
            Some(Settings::Splitter {
                input_priority: Priority::Right,
                output_priority: Priority::None,
                filter: None,
            })
        );

        let vertical = copy.flipped_vertically();
        let belt = by_name(&vertical, "belt");
        assert_eq!((belt.position, belt.direction), (at(3, 3), PlanDirection::East));
        assert_eq!(by_name(&vertical, "splitter").position, at(0, 0));
        assert_eq!(by_name(&vertical, "splitter").direction, PlanDirection::South);
    }

    #[test]
    fn centres_on_the_tile() {
        let copy = sample();
        assert_eq!(copy.centred_on(at(10, 10)), at(8, 8));
    }

    #[test]
    fn nothing_and_foreign_text() {
        assert_eq!(Clipboard::copy(&Plan::default(), "nauvis", &[PlanId(1)]), None);
        assert_eq!(Clipboard::from_text("{\"nodes\": []}"), None);
        assert_eq!(Clipboard::from_text("hello"), None);
    }
}
