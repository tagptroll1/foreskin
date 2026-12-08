//! The graph view (`ProductionGraphViewer` and its `Elements`): drawn from the session's view
//! models each frame. Geometry and input handling are plain code in `transform`, `layout`,
//! `link` and `interaction`; one file draws each sort of element.

mod consumer;
mod grid;
pub mod interaction;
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
mod tooltip;
pub mod transform;

use std::collections::HashMap;
use std::path::PathBuf;

use eframe::egui::{
    self, Color32, Event, Key, MouseWheelUnit, PointerButton, Rect, Sense, Stroke, StrokeKind, TextureId, Vec2,
};
use foreskin_data::icons::IconEntry;
use foreskin_data::model::{DataCache, DataObject, Icon};
use foreskin_graph::graph::Bounds;
use foreskin_graph::links::LinkType;
use foreskin_graph::nodes::Point;
use foreskin_graph::quality::ItemQualityPair;
use foreskin_graph::session::{Grid, NodeViewKind, Session};

use self::interaction::{Controller, Target};
use self::layout::{NodeLayout, node_at, rect};
use self::paint::Brush;
use self::style::{Detail, Style};
use self::transform::Viewport;
use crate::document::Document;
use crate::icons::IconTextures;
use crate::settings::store::{Settings, grid_unit};

/// Deleting more nodes than this is asked about.
const DELETE_WITHOUT_ASKING: usize = 10;
/// Pixels of smooth (touchpad) scrolling that make one zoom step.
const SCROLL_STEP: f32 = 50.0;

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

/// The canvas of one document; make a new one for another.
pub struct Canvas {
    controller: Controller,
    textures: IconTextures,
    /// Smooth scrolling not yet turned into zoom steps.
    scrolled: f32,
    size: Option<Vec2>,
    epoch: u32,
    /// Waiting for the answer to the delete question.
    confirm_delete: bool,
}

impl Canvas {
    pub fn new(graphics_dir: PathBuf) -> Self {
        Self {
            controller: Controller::default(),
            textures: IconTextures::new(graphics_dir),
            scrolled: 0.0,
            size: None,
            epoch: 0,
            confirm_delete: false,
        }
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
        }
        self.controller.prune(document.session());

        let (offset, scale) = document.view();
        let mut view = Viewport::new(offset, scale, area);
        if self.size.is_some_and(|size| size != area.size()) {
            view.limit(document.session().graph().bounds());
        }
        self.size = Some(area.size());

        let mut changed = false;
        if enabled && !self.confirm_delete {
            let hovered = response.contains_pointer();
            changed = self.input(ui.ctx(), document, &mut view, options, hovered);
        }
        if (view.offset, view.scale) != (offset, scale) {
            document.set_view(view.offset, view.scale);
        }
        // Comparing with the file is too slow to do while dragging.
        if changed && !self.controller.busy() {
            document.refresh_dirty();
        }

        let pointer = response
            .hover_pos()
            .filter(|_| enabled && !self.confirm_delete && !self.controller.busy())
            .map(|pos| view.screen_to_graph(pos));
        self.draw(ui, document.session(), view, options, pointer);
        self.delete_question(ui.ctx(), document);
    }

    /// Whether anything that is saved may have changed.
    fn input(
        &mut self,
        ctx: &egui::Context,
        document: &mut Document,
        view: &mut Viewport,
        options: Options,
        hovered: bool,
    ) -> bool {
        let (events, modifiers) = ctx.input(|i| (i.events.clone(), i.modifiers));
        let typing = ctx.memory(|m| m.focused().is_some());
        let mut changed = false;
        let mut delete = false;
        let mut target = Target {
            session: document.session_mut(),
            view,
            grid: options.grid,
            major: options.major,
            round_assemblers: options.round_assemblers,
            detail: options.detail,
        };
        let controller = &mut self.controller;
        controller.set_axis_lock(&mut target, modifiers.shift);
        for event in events {
            match event {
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
                    button,
                    pressed: false,
                    modifiers,
                    ..
                } => {
                    controller.mouse_up(button, modifiers);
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
        if delete && controller.can_delete() {
            if controller.selected.len() > DELETE_WITHOUT_ASKING {
                self.confirm_delete = true;
            } else {
                controller.delete_selected(target.session);
                changed = true;
            }
        }
        changed
    }

    fn delete_question(&mut self, ctx: &egui::Context, document: &mut Document) {
        if !self.confirm_delete {
            return;
        }
        let count = self.controller.selected.len();
        let response = egui::Modal::new(egui::Id::unique("confirm-delete")).show(ctx, |ui| {
            ui.strong("Confirm delete.");
            ui.label(format!("You are deleting {count} nodes. \nAre you sure?"));
            ui.horizontal(|ui| {
                let yes = ui.button("Yes").clicked();
                let no = ui.button("No").clicked();
                (yes || no).then_some(yes)
            })
            .inner
        });
        let closed = response.should_close().then_some(false);
        if let Some(delete) = response.inner.or(closed) {
            self.confirm_delete = false;
            if delete {
                self.controller.delete_selected(document.session_mut());
                document.refresh_dirty();
            }
        }
    }

    fn draw(&mut self, ui: &egui::Ui, session: &Session, view: Viewport, options: Options, pointer: Option<Point>) {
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
        let layouts: Vec<NodeLayout> = nodes.iter().map(NodeLayout::new).collect();
        let style = style::style(
            &layouts,
            view.visible_bounds(),
            view.scale,
            options.icons_only,
            options.icons_size,
            options.node_count_for_simple_view,
        );
        let mut scene = Scene {
            brush,
            options,
            style,
            data: session.data(),
            textures: &mut self.textures,
        };
        let by_id: HashMap<_, _> = layouts.iter().map(|node| (node.id, node)).collect();
        let links = session.link_views();
        let widths = link::link_widths(session, &links, options.dynamic_link_width);

        let icons_only = matches!(style, Style::IconsOnly { .. });
        let arrows = options.arrows_on_links && !options.dynamic_link_width && !icons_only;
        let mut widest: HashMap<_, f32> = HashMap::new();
        for (link, &width) in links.iter().zip(&widths) {
            for id in [link.supplier, link.consumer] {
                let entry = widest.entry(id).or_default();
                *entry = entry.max(width);
            }
            let (Some(supplier), Some(consumer)) = (by_id.get(&link.supplier), by_id.get(&link.consumer)) else {
                continue;
            };
            let from = supplier.tab(LinkType::Output, link.item);
            let to = consumer.tab(LinkType::Input, link.item);
            let (Some(from), Some(to)) = (from, to) else {
                continue;
            };
            // The icon view joins the icons.
            let (start, end) = if icons_only {
                (supplier.center, consumer.center)
            } else {
                (
                    from.connection_point(link.supplier_direction),
                    to.connection_point(link.consumer_direction),
                )
            };
            let (_, segments) = link::curve(start, end, link.supplier_direction, link.consumer_direction);
            let color = scene.item_color(link.item);
            link::draw(&scene.brush, &segments, width, color, arrows);
        }

        let highlighted = self.controller.highlighted(ui.input(|i| i.modifiers));
        for (node_view, layout) in nodes.iter().zip(&layouts) {
            let width = widest.get(&layout.id).copied().unwrap_or(0.0);
            node::draw(&mut scene, node_view, layout, highlighted.contains(&layout.id), width);
        }

        if let Some(zone) = self.controller.selection_zone() {
            let stroke = Stroke::new(2.0, Color32::from_rgb(100, 100, 200));
            painter.rect_stroke(scene.brush.rect(zone), 0.0, stroke, StrokeKind::Middle);
        }
        let tip = pointer.and_then(|point| {
            let id = node_at(&layouts, point)?.id;
            let (node, layout) = nodes.iter().zip(&layouts).find(|(node, _)| node.id == id)?;
            recipe::notice_tip(node, layout, point).or_else(|| match &node.kind {
                NodeViewKind::Recipe(shown) => recipe::building_tip(&scene, node, shown, layout, point),
                _ => None,
            })
        });
        if let Some(tip) = tip {
            tooltip::draw(&scene.brush, &tip);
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
