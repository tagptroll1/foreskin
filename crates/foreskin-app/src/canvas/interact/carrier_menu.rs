//! The "Belt" and "Inserter" submenus of an item tab: which carrier that tab counts in.

use foreskin_graph::links::LinkType;
use foreskin_graph::nodes::{CarrierKind, NodeId};
use foreskin_graph::quality::ItemQualityPair;
use foreskin_graph::session::Session;

use super::menu::{Action, Entry};
use crate::settings::carrier::{BeltTier, InserterKind};

/// A carrier of the preset: its label and item name.
type Offer = (&'static str, &'static str);

/// The entries after "Delete connections": a separator and the two submenus. Empty for fluids,
/// which have no badges.
pub fn entries(session: &Session, node: NodeId, side: LinkType, tab: ItemQualityPair) -> Vec<Entry> {
    let data = session.data();
    if data[tab.item].is_fluid() {
        return Vec::new();
    }
    let belts: Vec<Offer> = BeltTier::available(data)
        .into_iter()
        .map(|tier| (tier.name(), tier.item_name()))
        .collect();
    let inserters: Vec<Offer> = InserterKind::available(data)
        .into_iter()
        .map(|kind| (kind.name(), kind.item_name()))
        .collect();
    let chosen = |kind| {
        let found = session.graph().node(node)?.carrier_override(side, tab)?;
        found.name(kind).map(str::to_string)
    };
    let at = (node, side, tab);
    vec![
        Entry::Separator,
        submenu("Belt", at, CarrierKind::Belt, &belts, chosen(CarrierKind::Belt)),
        submenu(
            "Inserter",
            at,
            CarrierKind::Inserter,
            &inserters,
            chosen(CarrierKind::Inserter),
        ),
    ]
}

/// "Default" and one entry per carrier; the current choice is marked. A choice the preset does
/// not offer counts as the default, as it does for drawing.
fn submenu(
    label: &'static str,
    (node, side, tab): (NodeId, LinkType, ItemQualityPair),
    kind: CarrierKind,
    options: &[Offer],
    current: Option<String>,
) -> Entry {
    let current = current.filter(|name| options.iter().any(|(_, item)| item == name));
    let choice = |label, name: Option<&'static str>| Entry::Choice {
        label,
        selected: current.as_deref() == name,
        action: Action::TabCarrier {
            node,
            side,
            tab,
            kind,
            name,
        },
    };
    let mut entries = vec![choice("Default", None)];
    entries.extend(options.iter().map(|&(label, item)| choice(label, Some(item))));
    Entry::Submenu { label, entries }
}
