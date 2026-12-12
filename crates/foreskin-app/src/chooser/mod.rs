//! The item and recipe choosers (`IRChooserPanel`, `ItemChooserPanel`, `RecipeChooserPanel`):
//! this file is their state, `filter` what they list, `layout` their sizes, `placement` what a
//! pick adds and `view` the egui drawing.

pub mod filter;
pub mod layout;
pub mod placement;
mod view;

use eframe::egui::Pos2;
use foreskin_data::model::{DataCache, DataObject, FRange, GroupId, ItemId, QualityId, RecipeId};
use foreskin_graph::nodes::{NodeDirection, Point};
use foreskin_graph::quality::{ItemQualityPair, RecipeQualityPair};
use foreskin_graph::session::{Connect, Session};

use self::filter::{Entry, Filters, GroupList, KeyItem, Object, RecipeControls, RecipeFilters, working_group};
use self::placement::{Metrics, OriginKind, Pick, Picked, Placement};
use crate::canvas::interact::ChooserRequest;
use crate::settings::store::Settings;

/// The group a first chooser starts at.
const FIRST_GROUP: &str = "logistics";

#[derive(Debug, Clone)]
pub enum Kind {
    Items {
        /// Set when choosing what spoils or grows into the placement's item.
        origin: Option<(OriginKind, Vec<ItemId>)>,
    },
    Recipes(RecipeControls),
}

/// One open chooser.
#[derive(Debug, Clone)]
pub struct Chooser {
    /// The point the panel opens at, in screen coordinates.
    pub anchor: Pos2,
    pub kind: Kind,
    pub placement: Placement,
    /// The temperatures of the dragged fluid; ignored for a node added on its own.
    pub temperature: FRange,
    pub filter: String,
    pub name_only: bool,
    pub ignore_assembler: bool,
    pub show_hidden: bool,
    pub as_ingredient: bool,
    pub as_product: bool,
    pub as_fuel: bool,
    /// The entries of the quality dropdown.
    pub qualities: Vec<QualityId>,
    pub quality: usize,
    pub groups: Vec<GroupId>,
    pub selected: usize,
    /// The first visible row of icons.
    pub row: usize,
    /// Smooth scrolling not yet turned into rows.
    scrolled: f32,
    /// Not drawn yet.
    fresh: bool,
    /// Set when choosing the recipe of a machine planned on the map: only these are listed,
    /// and a pick is handed back instead of adding a node.
    only: Option<Vec<RecipeId>>,
}

impl Chooser {
    fn new(
        data: &DataCache,
        anchor: Pos2,
        kind: Kind,
        placement: Placement,
        settings: &Settings,
        last_group: Option<&str>,
    ) -> Self {
        let show_unavailable = settings.show_unavailable;
        let (groups, fixed_quality, controls) = match &kind {
            Kind::Items { origin } => {
                let requested = origin.as_ref().map(|(_, items)| items.as_slice());
                let groups = filter::item_groups(data, show_unavailable, requested);
                (groups, None, RecipeControls::default())
            }
            Kind::Recipes(controls) => {
                let groups = filter::recipe_groups(data, show_unavailable);
                (groups, placement.item.map(|item| item.quality), *controls)
            }
        };
        let mut qualities: Vec<QualityId> = match fixed_quality {
            Some(quality) => vec![quality],
            None => data.available_qualities().filter(|&q| data[q].enabled()).collect(),
        };
        if qualities.is_empty() {
            qualities.push(data.default_quality());
        }
        let find = |name: &str| groups.iter().position(|&group| data[group].name() == name);
        let selected = find(last_group.unwrap_or(FIRST_GROUP)).unwrap_or(0);
        Self {
            anchor,
            kind,
            placement,
            temperature: FRange::ignored(),
            filter: String::new(),
            name_only: settings.recipe_name_only_filter,
            ignore_assembler: settings.ignore_assembler_status,
            show_hidden: settings.show_hidden,
            as_ingredient: controls.as_ingredient,
            as_product: controls.as_product,
            as_fuel: true,
            qualities,
            quality: 0,
            groups,
            selected,
            row: 0,
            scrolled: 0.0,
            fresh: true,
            only: None,
        }
    }

    /// Lists only `recipes` and the groups holding one.
    fn restrict(&mut self, data: &DataCache, recipes: Vec<RecipeId>) {
        self.groups.retain(|&group| {
            let mut subgroups = data[group].subgroups.iter();
            subgroups.any(|&sub| data[sub].recipes.iter().any(|r| recipes.contains(r)))
        });
        self.selected = 0;
        self.only = Some(recipes);
    }

    /// The quality picked in the dropdown.
    fn picked_quality(&self) -> Option<QualityId> {
        self.qualities.get(self.quality).copied()
    }

    /// What every group shows now; moves away from an empty selected group.
    pub fn refresh(&mut self, data: &DataCache, show_unavailable: bool) -> Vec<GroupList> {
        let common = Filters {
            text: self.filter.clone(),
            ignore_assembler: self.ignore_assembler,
            show_hidden: self.show_hidden,
            show_unavailable,
        };
        let mut lists = match &self.kind {
            Kind::Items { origin } => {
                let requested = origin.as_ref().map(|(_, items)| items.as_slice());
                filter::items(data, &self.groups, &common, requested)
            }
            Kind::Recipes(controls) => {
                let key = self.placement.item.map(|pair| KeyItem {
                    item: pair.item,
                    default_quality: pair.quality == data.default_quality(),
                    temperature: self.temperature,
                    as_ingredient: self.as_ingredient,
                    as_product: self.as_product,
                    as_fuel: self.as_fuel,
                });
                if controls.grid {
                    let filters = RecipeFilters {
                        common,
                        name_only: self.name_only,
                        key,
                    };
                    filter::recipes(data, &self.groups, &filters)
                } else {
                    Vec::new()
                }
            }
        };
        if let Some(only) = &self.only {
            let wanted = |entry: &Entry| matches!(entry.object, Object::Recipe(recipe) if only.contains(&recipe));
            for list in &mut lists {
                for row in &mut list.rows {
                    row.retain(wanted);
                }
                list.rows.retain(|row| !row.is_empty());
            }
        }
        let selected = working_group(&lists, self.selected);
        if selected != self.selected {
            self.selected = selected;
            self.row = 0;
        }
        lists
    }
}

/// The chooser that is open, if any, and what outlives it.
#[derive(Debug, Default)]
pub struct Choosers {
    open: Option<Chooser>,
    /// The group last shown, by name: the next chooser starts there.
    last_group: Option<String>,
    /// The recipe picked for a planned machine, until [`Choosers::take_picked`].
    picked: Option<RecipeId>,
}

impl Choosers {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn current(&self) -> Option<&Chooser> {
        self.open.as_ref()
    }

    pub fn current_mut(&mut self) -> Option<&mut Chooser> {
        self.open.as_mut()
    }

    pub fn close(&mut self) {
        self.open = None;
    }

    /// A recipe chooser for a machine planned on the map: only `recipes` are listed, and the
    /// pick is kept for [`Choosers::take_picked`] instead of adding a node.
    pub fn open_machine_recipes(
        &mut self,
        data: &DataCache,
        anchor: Pos2,
        recipes: Vec<RecipeId>,
        settings: &Settings,
    ) {
        let controls = RecipeControls {
            grid: true,
            ..RecipeControls::default()
        };
        // Nothing is placed in the graph.
        let placement = Placement {
            item: None,
            connect: Connect::Disconnected,
            location: Point::new(0, 0),
            direction: NodeDirection::default(),
            offset_to_tabs: false,
            last_width: 0,
        };
        let kind = Kind::Recipes(controls);
        let last = self.last_group.as_deref();
        let mut chooser = Chooser::new(data, anchor, kind, placement, settings, last);
        let last_group = chooser.groups.get(chooser.selected).copied();
        chooser.restrict(data, recipes);
        let kept = chooser.groups.iter().position(|&group| Some(group) == last_group);
        chooser.selected = kept.unwrap_or(0);
        self.picked = None;
        self.open = Some(chooser);
    }

    pub fn take_picked(&mut self) -> Option<RecipeId> {
        self.picked.take()
    }

    /// Answers the canvas or the "Add" buttons. `ctrl` makes a passthrough instead of asking
    /// for a recipe.
    pub fn open(
        &mut self,
        session: &mut Session,
        request: ChooserRequest,
        settings: &Settings,
        metrics: Metrics,
        ctrl: bool,
    ) {
        self.open = None;
        match request {
            ChooserRequest::Item { screen, location } => {
                let placement = Placement {
                    item: None,
                    connect: Connect::Disconnected,
                    location: metrics.grid.align_point(location),
                    direction: session.graph().default_node_direction,
                    offset_to_tabs: false,
                    last_width: 0,
                };
                self.show_items(session.data(), screen, None, placement, settings);
            }
            ChooserRequest::Recipe {
                screen,
                location,
                item,
                temperature,
                connect,
                direction,
                offset_to_tabs,
            } => {
                let placement = Placement {
                    item,
                    connect,
                    location: metrics.grid.align_point(location),
                    direction,
                    offset_to_tabs,
                    last_width: 0,
                };
                self.new_node(session, screen, placement, temperature, settings, metrics, ctrl);
            }
        }
    }

    fn show_items(
        &mut self,
        data: &DataCache,
        anchor: Pos2,
        origin: Option<(OriginKind, Vec<ItemId>)>,
        placement: Placement,
        settings: &Settings,
    ) {
        let kind = Kind::Items { origin };
        let last = self.last_group.as_deref();
        self.open = Some(Chooser::new(data, anchor, kind, placement, settings, last));
    }

    #[allow(clippy::too_many_arguments)]
    fn new_node(
        &mut self,
        session: &mut Session,
        anchor: Pos2,
        mut placement: Placement,
        temperature: FRange,
        settings: &Settings,
        metrics: Metrics,
        ctrl: bool,
    ) {
        if ctrl {
            placement.pick(session, Pick::Passthrough, metrics);
            return;
        }
        let data = session.data();
        let key = placement
            .item
            .map(|pair| (pair.item, pair.quality == data.default_quality()));
        let controls = filter::recipe_controls(data, key, placement.connect, settings.show_unavailable);
        let kind = Kind::Recipes(controls);
        let last = self.last_group.as_deref();
        let mut chooser = Chooser::new(data, anchor, kind, placement, settings, last);
        if placement.connect != Connect::Disconnected {
            chooser.temperature = temperature;
        }
        self.open = Some(chooser);
    }

    /// An icon of an item chooser was clicked.
    pub fn pick_item(
        &mut self,
        session: &mut Session,
        item: ItemId,
        settings: &Settings,
        metrics: Metrics,
        ctrl: bool,
    ) {
        let Some(chooser) = self.open.take() else {
            return;
        };
        let Some(quality) = chooser.picked_quality() else {
            return;
        };
        let pair = ItemQualityPair::new(item, quality);
        let mut placement = chooser.placement;
        match chooser.kind {
            Kind::Items {
                origin: Some((kind, _)),
            } => {
                placement.pick_origin(session, kind, pair, metrics);
            }
            Kind::Items { origin: None } => {
                placement.item = Some(pair);
                let any = FRange::ignored();
                self.new_node(session, chooser.anchor, placement, any, settings, metrics, ctrl);
            }
            Kind::Recipes(_) => {}
        }
    }

    /// A recipe or a bottom button was clicked; `keep` (Shift) leaves the chooser open.
    pub fn pick(&mut self, session: &mut Session, pick: Pick, settings: &Settings, metrics: Metrics, keep: bool) {
        let Some(chooser) = &mut self.open else {
            return;
        };
        let anchor = chooser.anchor;
        match chooser.placement.pick(session, pick, metrics) {
            Picked::Origin(kind, items) => {
                let placement = chooser.placement;
                self.show_items(session.data(), anchor, Some((kind, items)), placement, settings);
            }
            // The one origin of an item closes the chooser whatever Shift says.
            Picked::Added(_) | Picked::Nothing => {
                if !keep || matches!(pick, Pick::Unspoil | Pick::Unplant) {
                    self.close();
                }
            }
        }
    }

    /// A recipe chooser's icon was clicked.
    pub fn pick_recipe(
        &mut self,
        session: &mut Session,
        recipe: RecipeId,
        settings: &Settings,
        metrics: Metrics,
        keep: bool,
    ) {
        let Some(quality) = self.open.as_ref().and_then(Chooser::picked_quality) else {
            return;
        };
        if self.open.as_ref().is_some_and(|chooser| chooser.only.is_some()) {
            self.picked = Some(recipe);
            self.close();
            return;
        }
        let pick = Pick::Recipe(RecipeQualityPair::new(recipe, quality));
        self.pick(session, pick, settings, metrics, keep);
    }

    /// Right click: enables or disables a recipe.
    pub fn toggle_recipe(&mut self, session: &mut Session, recipe: RecipeId) {
        let Some(data) = session.data_mut() else {
            log::error!("The data is in use; the recipe was not changed");
            return;
        };
        let enabled = data[recipe].enabled();
        data[recipe].set_enabled(!enabled);
        // The warnings of the nodes depend on it.
        session.update(|_, _| {});
    }

    fn remember_group(&mut self, data: &DataCache) {
        let shown = self.open.as_ref().and_then(|c| c.groups.get(c.selected));
        if let Some(&group) = shown {
            self.last_group = Some(data[group].name().to_string());
        }
    }
}

#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;
