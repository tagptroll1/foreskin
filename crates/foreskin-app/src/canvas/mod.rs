//! The graph view (`ProductionGraphViewer` and its `Elements`): drawn from the session's view
//! models each frame. Geometry and input handling are plain code in `transform`, `layout`,
//! `link` and `interact`; one file draws each sort of element.

pub mod annotations;
mod completed;
mod consumer;
mod dialogs;
pub mod graph;
pub mod grid;
pub mod guide_arrows;
pub mod interact;
pub mod layout;
pub mod link;
mod node;
mod paint;
mod passthrough;
mod plant;
mod recipe;
mod spoil;
pub mod style;
mod supplier;
mod tab;
pub(crate) mod tooltips;
pub mod transform;

use std::collections::HashMap;
use std::path::PathBuf;

use eframe::egui::{
    self, Color32, Event, Key, MouseWheelUnit, PointerButton, Rect, Sense, Stroke, StrokeKind, TextureId, Vec2,
};
use foreskin_data::icons::IconEntry;
use foreskin_data::model::{DataCache, DataObject, FRange, Icon};
use foreskin_graph::annotations::AnnotationId;
use foreskin_graph::graph::{Bounds, RateUnit};
use foreskin_graph::nodes::{NodeId, Point};
use foreskin_graph::quality::ItemQualityPair;
use foreskin_graph::session::{Connect, Grid, NodeViewKind};

use self::annotations::PropertiesRequest;
use self::guide_arrows::ArrowSettings;
use self::interact::controller::{Controller, MenuRequest, Target};
use self::interact::drag::DragSettings;
use self::interact::menu::Menu;
use self::interact::{ChooserRequest, PasteRequest};
use self::layout::{BadgeRows, node_at, rect};
use self::paint::Brush;
use self::style::{Detail, Style};
use self::transform::Viewport;
use crate::chooser::placement::Metrics;
use crate::document::Document;
use crate::icons::IconTextures;
use crate::key_pan;
use crate::settings::carrier::{BeltTier, Hands, InserterKind, hands};
use crate::settings::store::{Settings, grid_unit};

/// Deleting more nodes than this is asked about.
const DELETE_WITHOUT_ASKING: usize = 10;
/// Pixels of smooth (touchpad) scrolling that make one zoom step.
const SCROLL_STEP: f32 = 50.0;
/// The most seconds one frame pans for, so that a slow frame makes no jump.
const MAX_PAN_DT: f32 = 0.1;
/// How much faster WASD pans with Shift held.
const FAST_PAN: f32 = 5.0;

/// The settings that change how the graph looks and moves.
#[derive(Debug, Clone, Copy)]
struct Options {
    grid: Grid,
    major: i32,
    round_assemblers: bool,
    dynamic_link_width: bool,
    arrows_on_links: bool,
    flag_ou_supplied_nodes: bool,
    detail: Detail,
    icons_only: bool,
    icons_size: i32,
    node_count_for_simple_view: i32,
    dark: bool,
    smart_direction: bool,
    recipe_tooltip: bool,
    abbreviate_sci_packs: bool,
    arrows: ArrowSettings,
    show_belt_count: bool,
    belt_tier: BeltTier,
    show_inserter_count: bool,
    inserter_kind: InserterKind,
    /// Tabs may count in other kinds than the chosen one.
    hands: Hands,
    /// What tab rates are in; the graph's, set when a scene is made.
    rate_unit: RateUnit,
}

impl Options {
    fn new(settings: &Settings) -> Self {
        Self {
            grid: snapping(settings),
            major: grid_unit(settings.major_gridlines),
            round_assemblers: settings.round_assembler_count,
            dynamic_link_width: settings.dynamic_line_width,
            arrows_on_links: settings.arrows_on_links,
            flag_ou_supplied_nodes: settings.flag_ou_supplied_nodes,
            detail: Detail::from_setting(settings.level_of_detail),
            icons_only: settings.icons_only_view,
            icons_size: settings.icons_size,
            node_count_for_simple_view: settings.node_count_for_simple_view,
            dark: settings.flag_dark_mode,
            smart_direction: settings.smart_node_direction,
            recipe_tooltip: settings.show_recipe_tool_tip,
            abbreviate_sci_packs: settings.abbreviate_sci_packs,
            arrows: ArrowSettings::new(settings),
            show_belt_count: settings.show_belt_count,
            belt_tier: settings.belt_tier,
            show_inserter_count: settings.show_inserter_count,
            inserter_kind: settings.inserter_kind,
            hands: hands(settings),
            // Only a placeholder: a scene takes the unit of the graph it draws.
            rate_unit: settings.rate_unit(),
        }
    }

    /// The rows of badges every item tab has room for; a tab's own choices may add more.
    fn badge_rows(&self) -> BadgeRows {
        BadgeRows::new(self.show_belt_count, self.show_inserter_count)
    }

    fn layout_options(&self) -> style::LayoutOptions {
        style::LayoutOptions {
            badge_rows: self.badge_rows(),
            icons_only: self.icons_only,
            icons_size: self.icons_size,
            node_limit: self.node_count_for_simple_view,
        }
    }

    fn links(&self) -> DragSettings {
        DragSettings {
            smart_direction: self.smart_direction,
            icons_only: self.icons_only,
        }
    }
}

/// The minor grid nodes snap to.
fn snapping(settings: &Settings) -> Grid {
    Grid {
        unit: grid_unit(settings.minor_gridlines),
        show: settings.alt_gridlines,
    }
}

/// The direction WASD pans the graph in: keys held, and keys tapped within this frame.
/// None with Ctrl, Command or Alt.
fn pan_direction(input: &egui::InputState) -> Vec2 {
    let command = |m: egui::Modifiers| m.ctrl || m.command || m.alt;
    if command(input.modifiers) {
        return Vec2::ZERO;
    }
    key_pan::direction(|wanted| {
        input.key_down(wanted)
            || input.events.iter().any(|event| {
                matches!(
                    event,
                    Event::Key { key, pressed: true, repeat: false, modifiers, .. }
                        if *key == wanted && !command(*modifiers)
                )
            })
    })
}

/// What the element files draw with.
struct Scene<'a> {
    brush: Brush<'a>,
    options: Options,
    style: Style,
    data: &'a DataCache,
    textures: &'a mut IconTextures,
}

impl Scene<'_> {
    fn icon(&mut self, icon: &Icon) -> TextureId {
        let icons: &HashMap<String, IconEntry> = &self.data.icons;
        let ctx = self.brush.painter.ctx();
        self.textures.icon(ctx, icons, icon).id()
    }

    /// One of the app's own pictures.
    fn graphic(&mut self, file: &'static str, size: u32) -> TextureId {
        let ctx = self.brush.painter.ctx();
        self.textures.graphic(ctx, file, size).id()
    }

    /// The item's icon, with its quality's in the bottom right quarter.
    fn item_icon(&mut self, item: ItemQualityPair, area: Bounds) {
        let (icon, badge) = item.icon_layers(self.data);
        let texture = self.icon(icon);
        self.brush.image(texture, area);
        if let Some(badge) = badge {
            let texture = self.icon(badge);
            let (width, height) = (area.width / 2, area.height / 2);
            self.brush
                .image(texture, rect(area.x + width, area.y + height, width, height));
        }
    }

    fn item_color(&self, item: ItemQualityPair) -> Color32 {
        let color = self.data[item.item].base().average_color;
        Color32::from_rgb(color.r, color.g, color.b)
    }
}

/// What a delete that is asked about would take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DeleteQuestion {
    /// "Delete selected nodes", or Delete without annotations selected.
    Nodes,
    /// The selected nodes and annotations.
    Selection,
}

/// The canvas of one document; make a new one for another.
pub struct Canvas {
    controller: Controller,
    textures: IconTextures,
    /// Smooth scrolling not yet turned into zoom steps.
    scrolled: f32,
    /// Set while WASD pans: the movement in graph units still short of a whole one.
    pan: Option<Vec2>,
    area: Option<Rect>,
    epoch: u32,
    /// Waiting for the answer to the delete question.
    confirm_delete: Option<DeleteQuestion>,
    /// A right click waiting a frame for the clipboard text.
    menu_request: Option<MenuRequest>,
    paste_request: PasteRequest,
    menu: Option<Menu>,
}

impl Canvas {
    pub fn new(graphics_dir: PathBuf) -> Self {
        Self {
            controller: Controller::default(),
            textures: IconTextures::new(graphics_dir),
            scrolled: 0.0,
            pan: None,
            area: None,
            epoch: 0,
            confirm_delete: None,
            menu_request: None,
            paste_request: PasteRequest::default(),
            menu: None,
        }
    }

    /// What the choosers are to be opened for, if anything was asked since the last call.
    pub fn take_chooser_request(&mut self) -> Option<ChooserRequest> {
        self.controller.chooser.take()
    }

    /// The node a left click asked to edit since the last call.
    pub fn take_edit_request(&mut self) -> Option<NodeId> {
        self.controller.edit.take()
    }

    /// The node "Place on map" asked for since the last call.
    pub fn take_place_request(&mut self) -> Option<NodeId> {
        self.controller.place.take()
    }

    /// The nodes "Summarize" asked for since the last call.
    pub fn take_summarize_request(&mut self) -> Option<Vec<NodeId>> {
        self.controller.summarize.take()
    }

    /// The annotation a click or menu asked the properties of since the last call.
    pub fn take_properties_request(&mut self) -> Option<PropertiesRequest> {
        self.controller.properties.take()
    }

    /// An added label was kept: it becomes the whole selection.
    pub fn select_only(&mut self, id: AnnotationId) {
        self.controller.selected.clear();
        self.controller.annotations.selected = [id].into();
    }

    /// `ClearSelection`: nothing stays selected.
    pub fn clear_selection(&mut self) {
        self.controller.selected.clear();
        self.controller.annotations.selected.clear();
    }

    /// The chooser is gone: stops drawing the link that asked for it.
    pub fn release_link(&mut self) {
        self.controller.held_link = None;
    }

    /// The "Add Item" (`item`) and "Add Recipe" buttons: a node in the middle of the view, the
    /// chooser in its top left corner.
    pub fn add_request(&self, document: &Document, item: bool) -> Option<ChooserRequest> {
        let area = self.area?;
        let (offset, scale) = document.view();
        let location = Viewport::new(offset, scale, area).screen_to_graph(area.center());
        let screen = area.min + Vec2::splat(15.0);
        Some(if item {
            ChooserRequest::Item { screen, location }
        } else {
            ChooserRequest::Recipe {
                screen,
                location,
                item: None,
                temperature: FRange::ignored(),
                connect: Connect::Disconnected,
                direction: document.session().graph().default_node_direction,
                offset_to_tabs: false,
            }
        })
    }

    /// Where the graph was last drawn.
    pub fn area(&self) -> Option<Rect> {
        self.area
    }

    pub fn textures_mut(&mut self) -> &mut IconTextures {
        &mut self.textures
    }

    /// How a node added by a chooser is measured and snapped.
    pub fn metrics(settings: &Settings) -> Metrics {
        let options = Options::new(settings);
        Metrics {
            grid: options.grid,
            round_assemblers: options.round_assemblers,
            detail: options.detail,
            badge_rows: options.badge_rows(),
        }
    }

    /// The "Autoconnect" button.
    pub fn autoconnect(&mut self, document: &mut Document) {
        document.edit(|session| session.autoconnect());
    }

    /// "Align Selected".
    pub fn align_selected(&mut self, document: &mut Document, settings: &Settings) {
        let selected: Vec<_> = self.controller.selected.iter().copied().collect();
        document.edit(|session| session.align_nodes(&selected, snapping(settings)));
    }

    /// Draws the graph into the rest of `ui` and, if `enabled`, handles input.
    pub fn show(&mut self, ui: &mut egui::Ui, document: &mut Document, settings: &Settings, enabled: bool) {
        let options = Options::new(settings);
        let area = ui.available_rect_before_wrap();
        let response = ui.allocate_rect(area, Sense::click_and_drag());
        if self.epoch != document.session().epoch() {
            self.epoch = document.session().epoch();
            self.controller = Controller::default();
            self.menu_request = None;
            self.menu = None;
            self.pan = None;
        }
        self.controller.prune(document.session(), document.annotations());

        let (offset, scale) = document.view();
        let mut view = Viewport::new(offset, scale, area);
        if self.area.is_some_and(|old| old.size() != area.size()) {
            view.limit(document.session().graph().bounds());
        }
        self.area = Some(area);

        let mut changed = false;
        let panned = self.pan.is_some();
        if enabled && self.confirm_delete.is_none() {
            let hovered = response.contains_pointer();
            let double = response
                .double_clicked()
                .then(|| response.interact_pointer_pos())
                .flatten();
            changed = self.input(ui.ctx(), document, &mut view, options, settings, hovered, double);
        } else {
            self.pan = None;
        }
        if (view.offset, view.scale) != (offset, scale) {
            document.set_view(view.offset, view.scale);
        }
        // Comparing with the file is too slow to do while dragging or panning; a pan is
        // compared once, when it is over.
        let pan_ended = panned && self.pan.is_none();
        if pan_ended || (changed && self.pan.is_none() && !self.controller.busy()) {
            document.refresh_dirty();
        }

        let active = enabled && self.confirm_delete.is_none() && self.menu.is_none();
        let pointer = response
            .hover_pos()
            .filter(|_| active)
            .map(|pos| view.screen_to_graph(pos));
        if let Some(point) = pointer
            && let Some(cursor) = self.controller.cursor(document.annotations(), point, view.scale)
        {
            ui.ctx().set_cursor_icon(cursor);
        }
        // No tooltips while something is dragged.
        let pointer = pointer.filter(|_| !self.controller.busy());
        self.draw(ui, document, view, options, pointer);
        self.show_menu(ui.ctx(), document, settings);
        self.delete_question(ui.ctx(), document);
    }

    /// Whether anything that is saved may have changed.
    #[allow(clippy::too_many_arguments)]
    fn input(
        &mut self,
        ctx: &egui::Context,
        document: &mut Document,
        view: &mut Viewport,
        options: Options,
        settings: &Settings,
        hovered: bool,
        double_clicked: Option<egui::Pos2>,
    ) -> bool {
        let (events, modifiers, now) = ctx.input(|i| (i.events.clone(), i.modifiers, i.time));
        let typing = ctx.memory(|m| m.focused().is_some());
        let mut changed = false;
        let mut delete = false;
        // Ctrl+Z (false) or Ctrl+Shift+Z (true), the last one of the frame.
        let mut history = None;
        let (session, layer) = document.parts_mut();
        let mut target = Target {
            session,
            annotations: layer,
            shapes: annotations::shape_defaults(settings),
            view,
            grid: options.grid,
            major: options.major,
            round_assemblers: options.round_assemblers,
            detail: options.detail,
            links: options.links(),
            layout: options.layout_options(),
        };
        let controller = &mut self.controller;
        controller.set_axis_lock(&mut target, modifiers.shift);
        // The clipboard text asked for by a right click in the last frame.
        let waiting = self.menu_request.take();
        let mut clipboard = String::new();
        for event in events {
            match event {
                // Too late for its menu, it is dropped.
                Event::Paste(text) if self.paste_request.claim(now) => clipboard = text,
                Event::Paste(text) if !typing => changed |= controller.paste(&mut target, &text),
                Event::Copy | Event::Cut if !typing => {
                    let cut = event == Event::Cut;
                    if let Some(text) = controller.copy(target.session, target.annotations, cut) {
                        ctx.copy_text(text);
                        changed |= cut;
                    }
                }
                Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    modifiers,
                } if hovered && target.view.rect.contains(pos) => {
                    // Keys go to the graph once it is clicked.
                    ctx.memory_mut(|m| {
                        if let Some(id) = m.focused() {
                            m.surrender_focus(id);
                        }
                    });
                    controller.mouse_down(&mut target, pos, button, modifiers);
                }
                Event::PointerButton {
                    pos,
                    button,
                    pressed: false,
                    modifiers,
                } => {
                    controller.mouse_up(&mut target, pos, button, modifiers);
                    changed |= matches!(
                        button,
                        PointerButton::Primary | PointerButton::Middle | PointerButton::Secondary
                    );
                }
                Event::PointerMoved(pos) => controller.mouse_move(&mut target, pos),
                Event::MouseWheel { unit, delta, .. } if hovered && delta.y != 0.0 => {
                    let Some(pos) = ctx.input(|i| i.pointer.latest_pos()) else {
                        continue;
                    };
                    let steps = match unit {
                        MouseWheelUnit::Point => {
                            self.scrolled += delta.y;
                            let steps = (self.scrolled / SCROLL_STEP) as i32;
                            self.scrolled -= steps as f32 * SCROLL_STEP;
                            steps
                        }
                        _ => delta.y.signum() as i32,
                    };
                    for _ in 0..steps.unsigned_abs() {
                        target.view.zoom(pos, steps > 0);
                        target.view.limit(target.session.graph().bounds());
                        changed = true;
                    }
                }
                Event::Key {
                    key: Key::Delete,
                    pressed: false,
                    ..
                } if !typing => delete = true,
                Event::Key {
                    key: Key::Z,
                    pressed: true,
                    modifiers,
                    ..
                } if !typing && modifiers.command && !modifiers.alt => history = Some(modifiers.shift),
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } if !typing && !modifiers.command && !modifiers.alt => {
                    changed |= controller.key(&mut target, key, modifiers.shift);
                }
                _ => {}
            }
        }
        controller.update_link(&mut target, modifiers.command);
        if let Some(request) = waiting {
            self.menu = controller.open_menu(target.session, request, &clipboard);
        }
        if let Some(request) = controller.menu_request.take() {
            self.menu = None;
            self.menu_request = Some(request);
            self.paste_request.ask(now);
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            ctx.request_repaint();
        }
        if let Some(pos) = double_clicked {
            controller.double_click(&mut target, pos);
        }
        if delete && controller.can_delete() {
            let what = if controller.annotations.selected.is_empty() {
                DeleteQuestion::Nodes
            } else {
                DeleteQuestion::Selection
            };
            self.delete(document, what);
            changed = true;
        }
        if let Some(redo) = history {
            changed |= self.step_history(document, redo);
        }
        if typing {
            self.pan = None;
        } else {
            self.pan_keys(ctx, view, document.session().graph().bounds());
        }
        changed
    }

    /// Slides the view while WASD is held, by the time the frame took.
    fn pan_keys(&mut self, ctx: &egui::Context, view: &mut Viewport, bounds: Bounds) {
        let (direction, dt, fast) = ctx.input(|i| (pan_direction(i), i.stable_dt, i.modifiers.shift));
        if direction == Vec2::ZERO {
            self.pan = None;
            return;
        }
        let speed = if fast { FAST_PAN } else { 1.0 };
        let delta = key_pan::delta(direction, dt.min(MAX_PAN_DT)) * speed / view.scale;
        let step = self.pan.unwrap_or_default() + delta;
        // The offset is in whole graph units; the rest is kept for the next frame.
        let (x, y) = (step.x as i32, step.y as i32);
        self.pan = Some(step - Vec2::new(x as f32, y as f32));
        view.pan(x, y);
        view.limit(bounds);
        // Held keys send no events of their own.
        ctx.request_repaint();
    }

    /// For when the graph is no longer shown: a pan under way is over.
    pub fn end_pan(&mut self, document: &mut Document) {
        if self.pan.take().is_some() {
            document.refresh_dirty();
        }
    }

    /// Undo or redo; ids that are gone leave the selection.
    pub(super) fn step_history(&mut self, document: &mut Document, redo: bool) -> bool {
        let done = if redo { document.redo() } else { document.undo() };
        if done {
            self.controller.prune(document.session(), document.annotations());
        }
        done
    }

    fn draw(&mut self, ui: &egui::Ui, document: &Document, view: Viewport, options: Options, pointer: Option<Point>) {
        let session = document.session();
        let painter = ui.painter_at(view.rect);
        let brush = Brush {
            painter: &painter,
            view,
        };
        let colors = grid::GridColors::new(options.dark);
        painter.rect_filled(view.rect, 0.0, colors.background);
        if options.grid.show {
            grid::draw(&brush, options.grid.unit, options.major, colors);
        }
        if let Some(axis) = self.controller.locked_axis(options.grid) {
            grid::draw_locked_axis(&brush, axis);
        }

        let nodes = layout::node_views(session, options.round_assemblers, options.detail);
        let (layouts, style) =
            style::layouts_and_style(&nodes, view.visible_bounds(), view.scale, options.layout_options());
        let modifiers = ui.input(|i| i.modifiers);
        // Behind the links and nodes.
        let chosen = self.controller.highlighted_annotations(modifiers);
        annotations::draw::draw(&brush, document.annotations(), &chosen);
        let mut scene = Scene {
            brush,
            options: Options {
                rate_unit: session.graph().rate_unit,
                ..options
            },
            style,
            data: session.data(),
            textures: &mut self.textures,
        };
        let highlighted = self.controller.highlighted(modifiers);
        graph::draw(&mut scene, session, &nodes, &layouts, &highlighted);
        let arrows = graph::link_arrows(&scene);

        if let Some(link) = self.controller.link().or(self.controller.held_link.as_ref()) {
            for line in link.lines(session, &layouts, options.links()) {
                let (_, segments) = link::curve(
                    line.supplier,
                    line.consumer,
                    line.supplier_direction,
                    line.consumer_direction,
                );
                let color = scene.item_color(line.item);
                link::draw(&scene.brush, &segments, link::MIN_LINK_WIDTH, color, arrows);
            }
        }

        if let Some(zone) = self.controller.draw_zone() {
            annotations::draw::draw_zone(&scene.brush, zone);
        }

        let zone = self.controller.selection_zone();
        if let Some(zone) = zone {
            let stroke = Stroke::new(2.0, Color32::from_rgb(100, 100, 200));
            painter.rect_stroke(scene.brush.rect(zone), 0.0, stroke, StrokeKind::Middle);
        }
        guide_arrows::draw(&painter, view, session, options.arrows);

        if zone.is_some() {
            let summary = tooltips::selection_summary(&nodes, self.controller.boxed());
            tooltips::draw_hint(&scene.brush, &summary);
        }
        let hovered = pointer.and_then(|point| {
            let id = node_at(&layouts, point)?.id;
            let (node, layout) = nodes.iter().zip(&layouts).find(|(node, _)| node.id == id)?;
            Some((node, layout, point))
        });
        if let Some((node, layout, point)) = hovered {
            if options.recipe_tooltip {
                let right = Point::new(layout.center.x + layout.width / 2, layout.center.y);
                let anchor = view.graph_to_screen(right.x as f32, right.y as f32);
                tooltips::draw_recipe(&mut scene, node, anchor, options.abbreviate_sci_packs);
            }
            let hover = tooltips::hover(session, node, layout, point, || match &node.kind {
                NodeViewKind::Recipe(shown) => recipe::building_tip(&scene, node, shown, layout, point),
                _ => None,
            });
            if let Some(tip) = hover.tip {
                tooltips::draw(&scene.brush, &tip);
            }
            if let Some(hint) = hover.hint {
                tooltips::draw_hint(&scene.brush, &hint);
            }
        }
        if session.paused() {
            let stroke = Stroke::new(5.0, Color32::from_rgb(255, 80, 80));
            let border = Rect::from_min_size(view.rect.min, view.rect.size() - Vec2::splat(3.0));
            painter.rect_stroke(border, 0.0, stroke, StrokeKind::Middle);
        }
    }
}

#[cfg(test)]
mod tests;
