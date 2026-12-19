//! Item tabs (`ItemTabElement.Draw`).

use eframe::egui::Color32;
use foreskin_graph::links::LinkType;
use foreskin_graph::nodes::NodeDirection;
use foreskin_graph::session::TabView;

use super::layout::{BADGE_HEIGHT, TabBox, rect, tab_overrides};
use super::paint::{VerticalAlign, color, points};
use super::{Options, Scene};
use crate::settings::carrier::{BeltTier, InserterKind, carrier_count};

const ICON_SIZE: i32 = 32;
const BORDER: i32 = 3;
/// The height of a line of text the C# element measures.
const TEXT_HEIGHT: i32 = 11;
const FONT: f32 = points(6.0);

pub fn draw(scene: &mut Scene, tab: &TabView, area: &TabBox, direction: NodeDirection) {
    let bounds = area.bounds();
    let (x, y) = (area.center.x, area.center.y);
    let (half_width, half_height) = (bounds.width / 2, bounds.height / 2);
    scene.brush.fill_round(bounds, BORDER as f32, Color32::WHITE);

    // The direction sign, unless arrows on the links show it.
    if scene.options.dynamic_link_width || !scene.options.arrows_on_links {
        let (base, tip) = match direction {
            NodeDirection::Up => (y + half_height, y - half_height),
            NodeDirection::Down => (y - half_height, y + half_height),
        };
        let corners = [(x - half_width, base), (x + half_width, base), (x, tip)];
        scene.brush.polygon(&corners, Color32::from_black_alpha(40));
    }

    scene
        .brush
        .stroke_round(bounds, BORDER as f32, 3.0, color(tab.border.color()));

    // The simple view has no rate texts or icons.
    if !scene.style.detailed() {
        return;
    }
    // The badge strip is on the far side; the text and icon use the rest, as without badges.
    let far = if area.far_side_below(direction) { 1 } else { -1 };
    let strip = area.badge_strip;
    let base_height = bounds.height - strip;
    let (cy, half_base) = (y - far * strip / 2, base_height / 2);
    let offset = (TEXT_HEIGHT + BORDER - base_height - 10) / 2;
    let icon_x = x - half_width + BORDER * 3 / 2;
    let (text_y, align, icon_y) = match tab.side {
        LinkType::Output => (cy + offset, VerticalAlign::Top, cy + half_base - BORDER - ICON_SIZE),
        LinkType::Input => (cy - offset, VerticalAlign::Bottom, cy - half_base + BORDER),
    };
    scene
        .brush
        .text(&tab.text, x as f32, text_y as f32, align, FONT, f32::INFINITY, false);
    scene.item_icon(tab.item, rect(icon_x, icon_y, ICON_SIZE, ICON_SIZE));
    if strip > 0 {
        let edge = cy + far * half_base;
        draw_badges(scene, tab, bounds.x, bounds.width, edge, far);
    }
}

/// Which carrier a badge counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Carrier {
    Belt(BeltTier),
    Inserter(InserterKind),
}

impl Carrier {
    fn item_name(self) -> &'static str {
        match self {
            Self::Belt(tier) => tier.item_name(),
            Self::Inserter(kind) => kind.item_name(),
        }
    }

    fn fallback(self) -> &'static str {
        match self {
            Self::Belt(_) => "belt",
            Self::Inserter(_) => "ins",
        }
    }
}

/// The badges a tab shows, belt first: none for fluids, no rate or the simple view. The tab's own
/// choices (`over`) count whether or not the setting shows badges, and win over its carriers.
fn badges(
    options: &Options,
    detailed: bool,
    fluid: bool,
    rate: f64,
    over: (Option<BeltTier>, Option<InserterKind>),
) -> Vec<(Carrier, u32)> {
    let mut found = Vec::new();
    if !detailed || fluid {
        return found;
    }
    let belt = over.0.or(options.show_belt_count.then_some(options.belt_tier));
    if let Some(tier) = belt
        && let Some(count) = carrier_count(rate, options.rate_unit, tier.items_per_second())
    {
        found.push((Carrier::Belt(tier), count));
    }
    let inserter = over.1.or(options.show_inserter_count.then_some(options.inserter_kind));
    if let Some(kind) = inserter
        && let Some(count) = carrier_count(rate, options.rate_unit, kind.rate(options.hands))
    {
        found.push((Carrier::Inserter(kind), count));
    }
    found
}

/// The inserters of `kind` one machine needs for the rate it moves through the tab, if it has one.
fn per_machine_count(options: &Options, kind: InserterKind, per_machine_rate: Option<f64>) -> Option<u32> {
    carrier_count(per_machine_rate?, options.rate_unit, kind.rate(options.hands))
}

/// The count of a badge, with the per machine count of an inserter badge after it: `x100 (5)`.
fn badge_count_text(count: u32, per_machine: Option<u32>) -> String {
    match per_machine {
        Some(per) => format!("x{count} ({per})"),
        None => format!("x{count}"),
    }
}

/// Small labels in the strip of the tab, stacked away from `edge`, the end of the icon's part
/// of the tab; `far` is 1 when the strip is below it, -1 when above.
fn draw_badges(scene: &mut Scene, tab: &TabView, left: i32, width: i32, edge: i32, far: i32) {
    let fluid = scene.data[tab.item.item].is_fluid();
    let found = badges(
        &scene.options,
        scene.style.detailed(),
        fluid,
        tab.rate,
        tab_overrides(tab),
    );
    let icon_x = left + BORDER;
    let width = width - BORDER * 2;
    for (row, (carrier, count)) in (0..).zip(found) {
        let y = if far > 0 {
            edge + row * BADGE_HEIGHT
        } else {
            edge - (row + 1) * BADGE_HEIGHT
        };
        let area = rect(icon_x, y, width, BADGE_HEIGHT);
        scene
            .brush
            .fill_round(area, 2.0, Color32::from_rgba_unmultiplied(255, 255, 255, 210));
        let per_machine = match carrier {
            Carrier::Inserter(kind) => per_machine_count(&scene.options, kind, tab.per_machine_rate),
            Carrier::Belt(_) => None,
        };
        let count = badge_count_text(count, per_machine);
        let data = scene.data;
        let label = match data.items().get(carrier.item_name()) {
            Some(&id) => {
                let texture = scene.icon(&data[id].base.icon);
                scene.brush.image(texture, rect(icon_x, y, BADGE_HEIGHT, BADGE_HEIGHT));
                count
            }
            None => format!("{} {count}", carrier.fallback()),
        };
        let text_x = icon_x + width / 2 + if label.starts_with('x') { BADGE_HEIGHT / 2 } else { 0 };
        scene.brush.text(
            &label,
            text_x as f32,
            y as f32,
            VerticalAlign::Top,
            FONT,
            f32::INFINITY,
            false,
        );
    }
}

#[cfg(test)]
mod tests {
    use foreskin_graph::graph::RateUnit;

    use super::*;
    use crate::settings::store::Settings;

    fn options(belt: bool, inserter: bool) -> Options {
        let settings = Settings {
            show_belt_count: belt,
            show_inserter_count: inserter,
            ..Settings::default()
        };
        Options::new(&settings)
    }

    const NONE: (Option<BeltTier>, Option<InserterKind>) = (None, None);

    #[test]
    fn badges_follow_the_toggles() {
        assert!(badges(&options(false, false), true, false, 20.0, NONE).is_empty());
        let belt = badges(&options(true, false), true, false, 20.0, NONE);
        assert_eq!(belt, [(Carrier::Belt(BeltTier::Yellow), 2)]);
        let both = badges(&options(true, true), true, false, 15.0, NONE);
        assert_eq!(both.len(), 2);
        assert_eq!(both[0], (Carrier::Belt(BeltTier::Yellow), 1));
        assert!(matches!(both[1].0, Carrier::Inserter(InserterKind::Inserter)));
        // 15 per second needs ceil(15 / (60 / 70)) = 18 plain inserters.
        assert_eq!(both[1].1, 18);
    }

    #[test]
    fn no_badges_in_the_simple_view_nor_for_fluids_nor_zero_rates() {
        let on = options(true, true);
        assert!(badges(&on, false, false, 20.0, NONE).is_empty());
        assert!(badges(&on, true, true, 20.0, NONE).is_empty());
        assert!(badges(&on, true, false, 0.0, NONE).is_empty());
        // Nor does a tab's own choice change that.
        let own = (Some(BeltTier::Blue), Some(InserterKind::Fast));
        assert!(badges(&on, false, false, 20.0, own).is_empty());
        assert!(badges(&on, true, true, 20.0, own).is_empty());
        assert!(badges(&on, true, false, 0.0, own).is_empty());
    }

    #[test]
    fn a_tab_override_shows_with_the_setting_off_and_replaces_the_global_tier() {
        let blue = (Some(BeltTier::Blue), None);
        // Off: only that tab's belt row, counted in blue belts (45/s): 100/s needs 3.
        let off = badges(&options(false, false), true, false, 100.0, blue);
        assert_eq!(off, [(Carrier::Belt(BeltTier::Blue), 3)]);
        // On: blue instead of yellow (7), the inserter row as before.
        let on = badges(&options(true, true), true, false, 100.0, blue);
        assert_eq!(on[0], (Carrier::Belt(BeltTier::Blue), 3));
        assert!(matches!(on[1].0, Carrier::Inserter(InserterKind::Inserter)));
        assert_eq!(badges(&options(true, false), true, false, 100.0, NONE)[0].1, 7);
        // Counts round up, at least one; the other tabs keep the global tier.
        assert_eq!(badges(&options(false, false), true, false, 0.5, blue)[0].1, 1);
        assert_eq!(badges(&options(false, false), true, false, 45.1, blue)[0].1, 2);
        assert!(badges(&options(false, false), true, false, 100.0, NONE).is_empty());
    }

    #[test]
    fn an_inserter_override_counts_with_its_own_speed() {
        let settings = Settings {
            show_inserter_count: false,
            bulk_inserter_hand_size: 4,
            ..Settings::default()
        };
        let options = Options::new(&settings);
        let stack = (None, Some(InserterKind::Stack));
        // A stack inserter with a hand of 4 moves 10 items per second.
        let found = badges(&options, true, false, 25.0, stack);
        assert_eq!(found, [(Carrier::Inserter(InserterKind::Stack), 3)]);
    }

    #[test]
    fn the_per_machine_count_uses_the_kind_of_the_badge() {
        // Global plain inserter (60/70 per second) with a fast override (2.31/s).
        let on = options(false, true);
        let fast = (None, Some(InserterKind::Fast));
        let found = badges(&on, true, false, 100.0, fast);
        let Carrier::Inserter(kind) = found[0].0 else {
            panic!("inserter badge")
        };
        assert_eq!(kind, InserterKind::Fast);
        let per = per_machine_count(&on, kind, Some(4.0));
        assert_eq!(per, Some(2));
        assert_eq!(badge_count_text(found[0].1, per), format!("x{} (2)", found[0].1));
        // The global kind is slower, so it needs more.
        assert_eq!(per_machine_count(&on, InserterKind::Inserter, Some(4.0)), Some(5));
    }

    #[test]
    fn the_per_machine_count_rounds_up_to_at_least_one() {
        let on = options(false, true);
        let fast = InserterKind::Fast.rate(on.hands);
        assert_eq!(per_machine_count(&on, InserterKind::Fast, Some(fast * 1.1)), Some(2));
        assert_eq!(per_machine_count(&on, InserterKind::Fast, Some(0.001)), Some(1));
        assert_eq!(per_machine_count(&on, InserterKind::Fast, None), None);
    }

    #[test]
    fn badge_text_without_a_per_machine_count_is_plain() {
        assert_eq!(badge_count_text(100, None), "x100");
        assert_eq!(badge_count_text(100, Some(5)), "x100 (5)");
        // Hidden inserter badges leave nothing to attach it to.
        assert!(badges(&options(false, false), true, false, 100.0, NONE).is_empty());
    }

    #[test]
    fn the_rate_unit_of_the_graph_is_converted() {
        let mut on = options(true, false);
        on.rate_unit = RateUnit::Per1Min;
        assert_eq!(badges(&on, true, false, 1200.0, NONE)[0].1, 2);
        assert_eq!(badges(&on, true, false, 900.0, NONE)[0].1, 1);
    }
}
