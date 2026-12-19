//! The context menus (`BaseNodeElement`, `RecipeNodeElement`, `PassthroughNodeElement`,
//! `ItemTabElement` and `ErrorNoticeElement` right clicks) as data, and what their entries do.

use std::collections::{BTreeSet, HashSet};

use eframe::egui::Pos2;
use foreskin_data::model::FRange;
use foreskin_graph::annotations::AnnotationId;
use foreskin_graph::links::LinkType;
use foreskin_graph::nodes::{CarrierKind, NodeId, NodeKind, NodeState, Point};
use foreskin_graph::quality::ItemQualityPair;
use foreskin_graph::save::NodeCopyOptions;
use foreskin_graph::session::{Connect, Fix, PasteSelection, Session};

use super::{ChooserRequest, carrier_menu};

/// The checked entries of "Paste selected options".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteOption {
    Assembler,
    ExtraProductivityMiners,
    ExtraProductivityNonMiners,
    Fuel,
    Modules,
    Beacon,
    BeaconModules,
}

impl PasteOption {
    pub fn checked(self, selection: &mut PasteSelection) -> &mut bool {
        match self {
            Self::Assembler => &mut selection.assembler,
            Self::ExtraProductivityMiners => &mut selection.extra_productivity_miners,
            Self::ExtraProductivityNonMiners => &mut selection.extra_productivity_non_miners,
            Self::Fuel => &mut selection.fuel,
            Self::Modules => &mut selection.modules,
            Self::Beacon => &mut selection.beacon,
            Self::BeaconModules => &mut selection.beacon_modules,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    AddItem,
    AddRecipe,
    DeleteNode(NodeId),
    DeleteSelected,
    Flip(NodeId),
    FlipSelected,
    ClearSelection,
    /// "Auto-connect disconnected inputs" / "outputs" of the selection.
    Autoconnect(LinkType),
    SimpleDraw(Vec<NodeId>, bool),
    /// "Mark node completed" and its relatives.
    Completed(Vec<NodeId>, bool),
    DefaultAssemblers(Vec<NodeId>),
    DefaultModules(Vec<NodeId>),
    RemoveModules(Vec<NodeId>),
    RemoveBeacons(Vec<NodeId>),
    PasteOptions(Vec<NodeId>, Box<NodeCopyOptions>),
    CopyOptions(NodeId),
    CopyKeyNode(NodeId),
    /// Switches to the map with the node's machines in hand, to be placed as a block.
    PlaceOnMap(NodeId),
    /// Opens the shopping list of these nodes.
    Summarize(Vec<NodeId>),
    PasteKeyNode(Vec<NodeId>, String),
    DeleteConnections(NodeId, LinkType, ItemQualityPair),
    /// Counts one item tab in this belt or inserter item (`None`: the global setting).
    TabCarrier {
        node: NodeId,
        side: LinkType,
        tab: ItemQualityPair,
        kind: CarrierKind,
        name: Option<&'static str>,
    },
    Fix(NodeId, Fix),
    /// The annotation entries, which the controller carries out.
    AddText,
    AddShape,
    Properties(AnnotationId),
    DeleteAnnotation(AnnotationId),
    /// The selected nodes and annotations.
    DeleteSelection,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    Item {
        label: &'static str,
        enabled: bool,
        action: Action,
    },
    /// Toggles without closing the menu.
    Check {
        label: &'static str,
        option: PasteOption,
    },
    /// One of a group of choices; the current one is `selected`.
    Choice {
        label: &'static str,
        selected: bool,
        action: Action,
    },
    /// Opens to the side.
    Submenu {
        label: &'static str,
        entries: Vec<Entry>,
    },
    Separator,
}

fn item(label: &'static str, action: Action) -> Entry {
    Entry::Item {
        label,
        enabled: true,
        action,
    }
}

/// What was right clicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Empty,
    Node(NodeId),
    Tab(NodeId, LinkType, ItemQualityPair),
    /// The error or warning sign.
    Notice(NodeId),
    Annotation(AnnotationId),
}

/// The menu of an annotation; `grouped` if it is selected along with something else.
pub fn annotation_entries(id: AnnotationId, grouped: bool) -> Vec<Entry> {
    let delete = if grouped {
        item("Delete selection", Action::DeleteSelection)
    } else {
        item("Delete", Action::DeleteAnnotation(id))
    };
    vec![item("Properties", Action::Properties(id)), Entry::Separator, delete]
}

#[derive(Debug, Clone, PartialEq)]
pub struct Menu {
    pub entries: Vec<Entry>,
    /// Where it was opened, on screen and in the graph.
    pub screen: Pos2,
    pub point: Point,
}

/// The fixes of the notice's current state; empty for a clean node.
pub fn fixes(session: &Session, id: NodeId) -> Vec<Fix> {
    match session.graph().node(id).map(|node| node.state()) {
        Some(NodeState::Error) => session.error_fixes(id),
        Some(NodeState::Warning) => session.warning_fixes(id),
        _ => Vec::new(),
    }
}

/// Left click on the notice: applies every fix offered.
pub fn auto_resolve(session: &mut Session, id: NodeId) {
    for fix in fixes(session, id) {
        apply_fix(session, id, fix);
    }
}

fn apply_fix(session: &mut Session, id: NodeId, fix: Fix) {
    // An earlier fix may have deleted the node.
    if session.graph().node(id).is_some()
        && let Err(error) = session.apply_fix(id, fix)
    {
        log::error!("{error}");
    }
}

/// The entries for `place`; empty where there is no menu. `clipboard` is its text.
pub fn entries(session: &Session, place: Place, selected: &BTreeSet<NodeId>, clipboard: &str) -> Vec<Entry> {
    match place {
        Place::Empty => vec![
            item("Add Item", Action::AddItem),
            item("Add Recipe", Action::AddRecipe),
            Entry::Separator,
            item("Add Text", Action::AddText),
            item("Add Shape", Action::AddShape),
        ],
        // It depends on the annotation selection: see `annotation_entries`.
        Place::Annotation(_) => Vec::new(),
        Place::Tab(node, side, tab) => {
            let linked = session.graph().node(node).is_some_and(|n| {
                let links = match side {
                    LinkType::Input => n.input_links(),
                    LinkType::Output => n.output_links(),
                };
                links.iter().any(|&l| session.graph()[l].item() == tab)
            });
            let mut menu = vec![Entry::Item {
                label: "Delete connections",
                enabled: linked,
                action: Action::DeleteConnections(node, side, tab),
            }];
            menu.extend(carrier_menu::entries(session, node, side, tab));
            menu
        }
        Place::Notice(id) => fixes(session, id)
            .into_iter()
            .map(|fix| item(fix.label(), Action::Fix(id, fix)))
            .collect(),
        Place::Node(id) => node_entries(session, id, selected, clipboard),
    }
}

/// Whether a selected node has an unlinked `side` tab of an item another side offers.
fn matched(session: &Session, selected: &BTreeSet<NodeId>, side: LinkType) -> bool {
    let graph = session.graph();
    let mut open = HashSet::new();
    let mut offered = HashSet::new();
    for node in selected.iter().filter_map(|&id| graph.node(id)) {
        let (tabs, links, others) = match side {
            LinkType::Input => (node.inputs(), node.input_links(), node.outputs()),
            LinkType::Output => (node.outputs(), node.output_links(), node.inputs()),
        };
        open.extend(
            tabs.iter()
                .filter(|&&tab| !links.iter().any(|&l| graph[l].item() == tab))
                .copied(),
        );
        offered.extend(others.iter().copied());
    }
    !open.is_disjoint(&offered)
}

fn node_entries(session: &Session, id: NodeId, selected: &BTreeSet<NodeId>, clipboard: &str) -> Vec<Entry> {
    let Some(node) = session.graph().node(id) else {
        return Vec::new();
    };
    let group = selected.len() > 1 && selected.contains(&id);
    let in_selection = selected.is_empty() || selected.contains(&id);
    let chosen: Vec<NodeId> = selected.iter().copied().collect();

    let mut menu = vec![item("Delete node", Action::DeleteNode(id))];
    if group {
        menu.push(item("Delete selected nodes", Action::DeleteSelected));
    }
    menu.push(Entry::Separator);
    menu.push(item("Flip node", Action::Flip(id)));
    if group {
        menu.push(item("Flip selected nodes", Action::FlipSelected));
    }
    if !selected.is_empty() {
        menu.push(Entry::Separator);
        menu.push(item("Clear selection", Action::ClearSelection));
    }

    let inputs = matched(session, selected, LinkType::Input);
    let outputs = matched(session, selected, LinkType::Output);
    if inputs || outputs {
        menu.push(Entry::Separator);
        if inputs {
            let action = Action::Autoconnect(LinkType::Input);
            menu.push(item("Auto-connect disconnected inputs", action));
        }
        if outputs {
            let action = Action::Autoconnect(LinkType::Output);
            menu.push(item("Auto-connect disconnected outputs", action));
        }
    }

    match node.kind() {
        NodeKind::Passthrough(passthrough) => {
            menu.push(Entry::Separator);
            let simple = passthrough.simple_draw();
            let (one, many) = if simple {
                ("Dont simple-draw node", "Dont simple-draw selected nodes")
            } else {
                ("Simple-draw node", "Simple-draw selected nodes")
            };
            menu.push(item(one, Action::SimpleDraw(vec![id], !simple)));
            if group {
                menu.push(item(many, Action::SimpleDraw(chosen.clone(), !simple)));
            }
        }
        NodeKind::Recipe(_) => recipe_entries(session, id, selected, clipboard, in_selection, &mut menu),
        _ => {}
    }

    menu.push(Entry::Separator);
    let done = node.is_completed();
    let (one, many) = if done {
        ("Unmark node completed", "Unmark selected nodes completed")
    } else {
        ("Mark node completed", "Mark selected nodes completed")
    };
    menu.push(item(one, Action::Completed(vec![id], !done)));
    if group {
        menu.push(item(many, Action::Completed(chosen.clone(), !done)));
    }

    menu.push(Entry::Separator);
    menu.push(item("Copy key node status", Action::CopyKeyNode(id)));
    if in_selection && foreskin_graph::save::read_key_node_clipboard(clipboard).is_some() {
        let targets = if selected.is_empty() { vec![id] } else { chosen.clone() };
        let action = Action::PasteKeyNode(targets, clipboard.to_string());
        menu.push(item("Paste key node status", action));
    }

    menu.push(Entry::Separator);
    if group {
        menu.push(item("Summarize selection", Action::Summarize(chosen)));
    } else {
        menu.push(item("Summarize node", Action::Summarize(vec![id])));
    }
    menu
}

fn recipe_entries(
    session: &Session,
    id: NodeId,
    selected: &BTreeSet<NodeId>,
    clipboard: &str,
    in_selection: bool,
    menu: &mut Vec<Entry>,
) {
    let recipe = |id: NodeId| match session.graph().node(id)?.kind() {
        NodeKind::Recipe(node) => Some(node),
        _ => None,
    };
    menu.push(Entry::Separator);
    menu.push(item("Place on map", Action::PlaceOnMap(id)));
    if in_selection {
        let mut ids: Vec<NodeId> = selected.iter().copied().filter(|&id| recipe(id).is_some()).collect();
        if !ids.contains(&id) {
            ids.push(id);
        }
        menu.push(Entry::Separator);
        menu.push(item(
            "Apply default assembler(s)",
            Action::DefaultAssemblers(ids.clone()),
        ));
        menu.push(item("Apply default modules", Action::DefaultModules(ids.clone())));
        let nodes = || ids.iter().filter_map(|&id| recipe(id));
        if nodes().any(|n| !n.assembler_modules().is_empty()) {
            menu.push(item("Remove modules", Action::RemoveModules(ids.clone())));
        }
        if nodes().any(|n| n.beacon().is_some()) {
            menu.push(item("Remove beacons", Action::RemoveBeacons(ids.clone())));
        }
        menu.push(Entry::Separator);

        if let Some(options) = session.read_node_options(clipboard) {
            let available = session.paste_availability(&ids, &options);
            if available.any() {
                let kind = session.data()[options.assembler.assembler].kind;
                let checks = [
                    (available.assembler, kind.type_name(false), PasteOption::Assembler),
                    (
                        available.extra_productivity_miners,
                        "Bonus Productivity (Miners)",
                        PasteOption::ExtraProductivityMiners,
                    ),
                    (
                        available.extra_productivity_non_miners,
                        "Bonus Productivity (non-Miners)",
                        PasteOption::ExtraProductivityNonMiners,
                    ),
                    (available.fuel, "Fuel", PasteOption::Fuel),
                    (available.modules, "Modules", PasteOption::Modules),
                    (available.beacon, "Beacon", PasteOption::Beacon),
                    (available.beacon, "Beacon Modules", PasteOption::BeaconModules),
                ];
                menu.extend(
                    checks
                        .into_iter()
                        .filter(|check| check.0)
                        .map(|(_, label, option)| Entry::Check { label, option }),
                );
                menu.push(Entry::Separator);
                let action = Action::PasteOptions(ids, Box::new(options));
                menu.push(item("Paste selected options", action));
                menu.push(Entry::Separator);
            }
        }
    } else {
        menu.push(Entry::Separator);
    }
    menu.push(item("Copy this assembler's options", Action::CopyOptions(id)));
}

/// What an entry leaves for the canvas to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    None,
    /// Delete the selected nodes, asking first if they are many.
    DeleteSelected,
    /// The same for "Delete selection", which takes annotations too.
    DeleteSelection,
    /// A new label at this point, with its properties window.
    AddText(Point),
    Copy(String),
    Choose(ChooserRequest),
    /// Put the node's machines on the map.
    PlaceOnMap(NodeId),
    /// Open the selection summary of these nodes.
    Summarize(Vec<NodeId>),
}

fn chooser(action: &Action, screen: Pos2, point: Point, session: &Session) -> ChooserRequest {
    if *action == Action::AddItem {
        return ChooserRequest::Item {
            screen,
            location: point,
        };
    }
    ChooserRequest::Recipe {
        screen,
        location: point,
        item: None,
        temperature: FRange {
            min: 0.0,
            max: 0.0,
            ignore: true,
        },
        connect: Connect::Disconnected,
        direction: session.graph().default_node_direction,
        offset_to_tabs: false,
    }
}

/// Does what `action` says. `paste` are the check marks.
pub fn perform(
    session: &mut Session,
    selected: &mut BTreeSet<NodeId>,
    paste: PasteSelection,
    action: Action,
    (screen, point): (Pos2, Point),
) -> Effect {
    let chosen: Vec<NodeId> = selected.iter().copied().collect();
    match action {
        Action::AddItem | Action::AddRecipe => return Effect::Choose(chooser(&action, screen, point, session)),
        Action::DeleteNode(id) => {
            session.delete_node(id);
            selected.remove(&id);
        }
        Action::DeleteSelected => return Effect::DeleteSelected,
        Action::Flip(id) => session.flip_nodes(&[id]),
        Action::FlipSelected => session.flip_nodes(&chosen),
        Action::ClearSelection => selected.clear(),
        Action::Autoconnect(side) => {
            session.autoconnect_selected(&chosen, side);
        }
        Action::SimpleDraw(ids, simple) => session.set_simple_draw(&ids, simple),
        Action::Completed(ids, done) => session.set_completed(&ids, done),
        Action::DefaultAssemblers(ids) => session.apply_default_assemblers(&ids),
        Action::DefaultModules(ids) => session.apply_default_modules(&ids),
        Action::RemoveModules(ids) => session.clear_assembler_modules(&ids),
        Action::RemoveBeacons(ids) => session.clear_beacons(&ids),
        Action::PasteOptions(ids, options) => session.paste_node_options(&ids, &options, paste),
        Action::CopyOptions(id) => return session.copy_node_options(id).map_or(Effect::None, Effect::Copy),
        Action::CopyKeyNode(id) => return session.copy_key_node(id).map_or(Effect::None, Effect::Copy),
        Action::PlaceOnMap(id) => return Effect::PlaceOnMap(id),
        Action::Summarize(ids) => return Effect::Summarize(ids),
        Action::PasteKeyNode(ids, json) => {
            session.paste_key_node(&ids, &json);
        }
        Action::DeleteConnections(node, side, tab) => session.delete_connections(node, side, tab),
        Action::TabCarrier {
            node,
            side,
            tab,
            kind,
            name,
        } => session.set_tab_carrier(node, side, tab, kind, name),
        Action::Fix(id, fix) => apply_fix(session, id, fix),
        Action::AddText
        | Action::AddShape
        | Action::Properties(_)
        | Action::DeleteAnnotation(_)
        | Action::DeleteSelection => {}
    }
    Effect::None
}
