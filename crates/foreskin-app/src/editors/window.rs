//! Showing the open editor over the canvas: placed beside its node (the recipe editor with
//! the recipe card on the other side), closed by Escape or a press outside.

use std::path::Path;

use eframe::egui::{self, Color32, Key, Order, Pos2, Rect, Shape, Stroke, pos2, vec2};
use foreskin_data::model::{Icon, RecipeId};
use foreskin_template::Library;

use super::layout::{ARROW, DEFAULT_MARGIN, ScreenRect, place_flow, place_recipe};
use super::recipe::RecipeCommand;
use super::widgets::Painting;
use super::{Editor, Editors, flow_view, recipe};
use crate::canvas::layout::{NodeLayout, node_views};
use crate::canvas::tooltips::{recipe_card, recipe_card_height};
use crate::canvas::transform::Viewport;
use crate::chooser::placement::Metrics;
use crate::document::Document;
use crate::icons::IconTextures;
use crate::settings::store::SettingsStore;

const RECIPE_WIDTH: f32 = 440.0;
const FLOW_WIDTH: f32 = 280.0;
const CARD_WIDTH: i32 = 200;
const PADDING: i8 = 6;
const BACKGROUND: Color32 = Color32::from_rgb(40, 40, 40);

fn to_rect(viewer: Rect, rect: ScreenRect) -> Rect {
    Rect::from_min_size(
        viewer.min + vec2(rect.x as f32, rect.y as f32),
        vec2(rect.width as f32, rect.height as f32),
    )
}

/// The screen points left and right of the node, in viewer coordinates.
fn anchors(document: &Document, viewer: Rect, node: &NodeLayout) -> ((i32, i32), (i32, i32)) {
    let (offset, scale) = document.view();
    let view = Viewport::new(offset, scale, viewer);
    let anchor = |x: i32| {
        let at = view.graph_to_screen(x as f32, node.center.y as f32) - viewer.min;
        (at.x as i32, at.y as i32)
    };
    (
        anchor(node.center.x - node.width / 2),
        anchor(node.center.x + node.width / 2),
    )
}

/// The triangle from the node to the panel beside it.
fn arrow(painter: &egui::Painter, tip: Pos2, panel: Rect) {
    let x = if panel.center().x < tip.x {
        panel.right()
    } else {
        panel.left()
    };
    let half = ARROW as f32 / 2.0;
    painter.add(Shape::convex_polygon(
        vec![tip, pos2(x, tip.y - half), pos2(x, tip.y + half)],
        BACKGROUND,
        Stroke::NONE,
    ));
}

/// The framed, scrolling panel at `position`, as tall as its content up to `max_height`;
/// returns its rect. `id` must be new for each open editor: egui remembers the size of an
/// Area and the content size of a ScrollArea by id, and a size remembered from another
/// editor would show this one cut short. `measuring` draws it invisible.
pub(super) fn show_panel(
    ctx: &egui::Context,
    id: egui::Id,
    position: Pos2,
    measuring: bool,
    max_height: f32,
    content: impl FnOnce(&mut egui::Ui),
) -> Rect {
    egui::Area::new(id)
        .order(Order::Middle)
        .fixed_pos(position)
        .show(ctx, |ui| {
            if measuring {
                ui.set_invisible();
            }
            // An Area hands its content only the size it had last frame, so content that grew
            // (a Grid's first frame is a sizing pass, then real rows) would stay cut short.
            ui.set_max_height(max_height.max(1.0) + 2.0 * f32::from(PADDING));
            egui::Frame::new()
                .fill(BACKGROUND)
                .inner_margin(PADDING)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(max_height.max(1.0))
                        .show(ui, content);
                });
        })
        .response
        .rect
}

impl Editors {
    /// Draws the open editor over `viewer` (the canvas) and does what is clicked.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        viewer: Rect,
        document: &mut Document,
        settings: &SettingsStore,
        textures: &mut IconTextures,
        metrics: Metrics,
        templates: &Path,
    ) {
        let Some(open) = &mut self.open else {
            return;
        };
        let session = document.session();
        let id = open.editor.node();
        if open.epoch != session.epoch() || session.graph().node(id).is_none() {
            self.open = None;
            return;
        }
        let views = node_views(session, metrics.round_assemblers, metrics.detail);
        let node = views
            .iter()
            .find(|view| view.id == id)
            .map(|view| NodeLayout::with_badge_rows(view, metrics.badge_rows));
        let Some(node) = node else {
            return;
        };
        let (left, right) = anchors(document, viewer, &node);
        let room = (viewer.width() as i32, viewer.height() as i32);
        let abbreviate = settings.get().abbreviate_sci_packs;
        let card = match &open.editor {
            Editor::Recipe(editor) => recipe::recipe_node(session, editor.node).map(|n| n.recipe().recipe),
            Editor::Flow(_) => None,
        };

        let fresh = open.placed.is_none();
        let position = open.placed.map_or(viewer.min, |(panel, _)| to_rect(viewer, panel).min);
        let mut flow_commands = Vec::new();
        let mut recipe_commands = Vec::new();
        let mut painting = Painting {
            data: session.data(),
            textures,
        };
        let max_height = viewer.height() - 2.0 * (DEFAULT_MARGIN + i32::from(PADDING)) as f32;
        let panel = show_panel(ctx, open.id(), position, fresh, max_height, |ui| match &open.editor {
            Editor::Recipe(editor) => {
                ui.set_width(RECIPE_WIDTH);
                recipe_commands = recipe::show(ui, editor, session, &mut painting);
            }
            Editor::Flow(editor) => {
                ui.set_width(FLOW_WIDTH);
                flow_commands = flow_view::show(ui, editor, session);
            }
        });

        if fresh {
            // The first frame of a new Area only lays it out; measure on the next one.
            if !open.warmed {
                open.warmed = true;
                ctx.request_repaint();
                return;
            }
            let size = (panel.width().ceil() as i32, panel.height().ceil() as i32);
            open.placed = Some(match card {
                Some(recipe) => {
                    let height = recipe_card_height(session.data(), recipe, abbreviate) as i32;
                    let locked = settings.get().locked_recipe_editor_position;
                    let (edit, card) = place_recipe(left, right, size, (CARD_WIDTH, height), room, locked);
                    (edit, Some(card))
                }
                None => (place_flow(left, size, room), None),
            });
            ctx.request_repaint();
            return;
        }

        let layer = egui::LayerId::new(Order::Middle, egui::Id::unique("node-editor-card"));
        let painter = ctx.layer_painter(layer);
        arrow(&painter, viewer.min + vec2(left.0 as f32, left.1 as f32), panel);
        let mut card_area = None;
        if let (Some(recipe), Some((_, Some(place)))) = (card, open.placed) {
            let shown = to_rect(viewer, place);
            card_area = Some(shown);
            draw_card(ctx, &painter, &mut painting, recipe, shown, abbreviate);
        }

        // Not for a press in the quality dropdown or the template window, which closes itself.
        let picking = matches!(&open.editor, Editor::Recipe(editor) if editor.picker.is_some());
        let dismissed = !picking
            && !egui::Popup::is_any_open(ctx)
            && ctx.input(|i| {
                let outside = i
                    .pointer
                    .interact_pos()
                    .is_some_and(|pos| !panel.contains(pos) && !card_area.is_some_and(|c| c.contains(pos)));
                i.key_pressed(Key::Escape) || (i.pointer.any_pressed() && outside)
            });

        let changed = !flow_commands.is_empty() || !recipe_commands.is_empty();
        let session = document.session_mut();
        match &mut open.editor {
            Editor::Recipe(editor) => {
                for command in recipe_commands {
                    if command == RecipeCommand::OpenTemplates {
                        editor.open_templates(session, &Library::new(templates));
                    }
                    editor.apply(session, command);
                }
            }
            Editor::Flow(editor) => {
                for command in flow_commands {
                    editor.apply(session, command);
                }
            }
        }
        if dismissed {
            self.close(session);
        }
        if changed || dismissed {
            document.refresh_dirty();
            ctx.request_repaint();
        }
    }
}

/// `RecipePanel`: the card of the edited recipe, filling `area`.
fn draw_card(
    ctx: &egui::Context,
    painter: &egui::Painter,
    painting: &mut Painting,
    recipe: RecipeId,
    area: Rect,
    abbreviate: bool,
) {
    let data = painting.data;
    let mut icon = |icon: &Icon| painting.textures.icon(ctx, &data.icons, icon).id();
    // The card draws its own arrow, left of itself.
    let anchor = pos2(area.left() - ARROW as f32, area.center().y);
    recipe_card(painter, data, &mut icon, recipe, anchor, abbreviate);
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAX: f32 = 300.0;

    /// One frame of the panel with `content` points of content; its rect.
    fn frame(ctx: &egui::Context, id: egui::Id, measuring: bool, content: f32) -> Rect {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0))),
            ..Default::default()
        };
        let mut rect = Rect::NOTHING;
        // `run_pass` repeats a pass egui asks to discard, as the app's frame loop does.
        let mut output = ctx.run_pass(input, |ctx| {
            rect = show_panel(ctx, id, pos2(10.0, 10.0), measuring, MAX, |ui| {
                ui.set_width(100.0);
                ui.allocate_space(vec2(100.0, content));
            });
        });
        // No renderer takes the texture uploads; dropping them unhandled panics.
        output.textures_delta.clear();
        rect
    }

    /// What `Editors::show` does for a newly opened editor: lay it out, measure, show.
    fn open(ctx: &egui::Context, serial: u64, content: f32) -> Rect {
        let id = egui::Id::unique(("node-editor", serial));
        frame(ctx, id, true, content);
        let measured = frame(ctx, id, true, content);
        let shown = frame(ctx, id, false, content);
        assert_eq!(measured.height(), shown.height());
        shown
    }

    fn expected(content: f32) -> f32 {
        content.min(MAX) + 2.0 * f32::from(PADDING)
    }

    #[test]
    fn every_open_fits_its_content_whatever_was_open_before() {
        let ctx = egui::Context::default();
        for (serial, content) in [(1, 60.0), (2, 250.0), (3, 20.0), (4, 900.0), (5, 120.0)] {
            let rect = open(&ctx, serial, content);
            assert!(
                (rect.height() - expected(content)).abs() < 1.0,
                "open {serial}: {} for {content}",
                rect.height()
            );
        }
    }

    #[test]
    fn content_growing_while_open_resizes_the_panel() {
        let ctx = egui::Context::default();
        let id = egui::Id::unique(("node-editor", 1u64));
        open(&ctx, 1, 80.0);
        let mut rect = Rect::NOTHING;
        for _ in 0..3 {
            rect = frame(&ctx, id, false, 200.0);
        }
        assert!((rect.height() - expected(200.0)).abs() < 1.0, "{}", rect.height());
        for _ in 0..3 {
            rect = frame(&ctx, id, false, 50.0);
        }
        assert!((rect.height() - expected(50.0)).abs() < 1.0, "{}", rect.height());
    }
}
