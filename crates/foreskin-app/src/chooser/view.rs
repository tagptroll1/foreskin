//! The egui drawing of the open chooser; everything it decides is in the sibling files.

use eframe::egui::{
    self, Align, Color32, Event, Key, Layout, MouseWheelUnit, Rect, Response, Sense, Stroke, StrokeKind, TextureId, Ui,
    UiBuilder, pos2, vec2,
};
use foreskin_data::model::{DataCache, DataObject, Icon, ItemId, RecipeId};

use super::filter::{Entry, GroupList, Object};
use super::layout::{self, Contents, Fit, IconGrid, VISIBLE_ROWS};
use super::placement::{Metrics, Pick};
use super::{Chooser, Choosers, Kind};
use crate::canvas::tooltips::{recipe_card, recipe_card_height};
use crate::document::Document;
use crate::icons::IconTextures;
use crate::settings::store::SettingsStore;

const DIM_GRAY: Color32 = Color32::from_rgb(105, 105, 105);
const SELECTED_GROUP: Color32 = Color32::from_rgb(244, 164, 96);
/// Pixels of smooth (touchpad) scrolling that make one row.
const SCROLL_STEP: f32 = 50.0;

const FILTER_LABEL: i32 = 44;
const NAME_ONLY: i32 = 100;
const IGNORE_ASSEMBLER: i32 = 130;
const SHOW_HIDDEN: i32 = 115;
const QUALITY_LABEL: i32 = 60;
const ROLE: [i32; 3] = [90, 75, 55];

/// What was clicked.
enum Act {
    Group(usize),
    Item(ItemId),
    Recipe(RecipeId),
    Toggle(RecipeId),
    Pick(Pick),
}

/// The bottom buttons, in their two rows.
fn footer(chooser: &Chooser) -> Vec<Vec<(&'static str, Pick, i32)>> {
    let Kind::Recipes(c) = &chooser.kind else {
        return Vec::new();
    };
    let rows = [
        vec![
            (c.source, "Source", Pick::Source, 70),
            (c.passthrough, "Pass-Through", Pick::Passthrough, 100),
            (c.output, "Output", Pick::Output, 70),
        ],
        vec![
            (c.unspoil, "UnSpoil", Pick::Unspoil, 70),
            (c.unplant, "UnPlant", Pick::Unplant, 70),
            (c.spoil, "Spoil", Pick::Spoil, 70),
            (c.plant, "Plant", Pick::Plant, 70),
        ],
    ];
    rows.into_iter()
        .map(|row| {
            row.into_iter()
                .filter(|button| button.0)
                .map(|(_, label, pick, width)| (label, pick, width))
                .collect::<Vec<_>>()
        })
        .filter(|row| !row.is_empty())
        .collect()
}

fn contents(chooser: &Chooser) -> Contents {
    let (recipes, grid, role_row, fuel_box) = match &chooser.kind {
        Kind::Items { .. } => (false, true, false, false),
        Kind::Recipes(c) => (true, c.grid, c.role_row, c.fuel_box),
    };
    let keyed = recipes && chooser.placement.item.is_some();
    let mut header = Vec::new();
    if grid {
        let mut filter_row = vec![FILTER_LABEL, layout::FILTER_TEXT_WIDTH];
        if recipes {
            filter_row.push(NAME_ONLY);
        }
        header.push(filter_row);
        header.push(vec![IGNORE_ASSEMBLER, SHOW_HIDDEN]);
    }
    // The quality is chosen here unless the item brought its own.
    if !keyed {
        header.push(vec![QUALITY_LABEL, layout::QUALITY_COMBO_WIDTH]);
    }
    if role_row {
        let boxes = if fuel_box { 3 } else { 2 };
        header.push(ROLE[..boxes].to_vec());
    }
    if keyed {
        header.push(vec![layout::ITEM_ICON]);
    }
    let rows = footer(chooser);
    Contents {
        header,
        header_extra: if keyed {
            layout::ITEM_ICON - layout::HEADER_LINE
        } else {
            0
        },
        groups: chooser.groups.len(),
        grid,
        footer_rows: rows.len() as i32,
        footer_width: rows
            .iter()
            .map(|row| row.iter().map(|button| button.2).sum::<i32>())
            .max()
            .unwrap_or(0),
    }
}

struct Painting<'a> {
    data: &'a DataCache,
    textures: &'a mut IconTextures,
}

impl Painting<'_> {
    fn icon(&mut self, ctx: &egui::Context, icon: &Icon) -> TextureId {
        self.textures.icon(ctx, &self.data.icons, icon).id()
    }

    fn image(&mut self, ui: &Ui, icon: &Icon, area: Rect, tint: Color32) {
        let texture = self.icon(ui.ctx(), icon);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(texture, area, uv, tint);
    }
}

fn name_or_dash(name: &str) -> &str {
    if name.is_empty() { "-" } else { name }
}

fn sized(ui: &mut Ui, width: i32, widget: impl egui::Widget) -> Response {
    ui.add_sized(vec2(width as f32, layout::HEADER_LINE as f32), widget)
}

/// A line of the header, wrapping on a narrow panel.
fn line(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.horizontal_wrapped(add);
}

fn header(ui: &mut Ui, chooser: &mut Chooser, painting: &mut Painting, fit: Fit) {
    let size = vec2(fit.width as f32, fit.header_height as f32);
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(area, 0.0, DIM_GRAY);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(area).layout(Layout::top_down(Align::Min)));
    let ui = &mut ui;
    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    ui.visuals_mut().override_text_color = Some(Color32::WHITE);

    let (recipes, grid, role_row, fuel_box) = match &chooser.kind {
        Kind::Items { .. } => (false, true, false, false),
        Kind::Recipes(c) => (true, c.grid, c.role_row, c.fuel_box),
    };
    let key = chooser.placement.item.filter(|_| recipes);
    let before = (
        chooser.filter.clone(),
        chooser.name_only,
        chooser.ignore_assembler,
        chooser.show_hidden,
        (chooser.as_ingredient, chooser.as_product, chooser.as_fuel),
    );
    if grid {
        line(ui, |ui| {
            sized(ui, FILTER_LABEL, egui::Label::new("Filter:"));
            let edit = egui::TextEdit::singleline(&mut chooser.filter);
            let edit = sized(ui, layout::FILTER_TEXT_WIDTH, edit);
            if chooser.fresh {
                edit.request_focus();
            }
            if recipes {
                let only = egui::Checkbox::new(&mut chooser.name_only, "Recipe Only");
                sized(ui, NAME_ONLY, only);
            }
        });
        line(ui, |ui| {
            let ignore = egui::Checkbox::new(&mut chooser.ignore_assembler, "Ignore Assembler");
            sized(ui, IGNORE_ASSEMBLER, ignore);
            let label = if recipes { "Show Disabled" } else { "Show Hidden" };
            sized(ui, SHOW_HIDDEN, egui::Checkbox::new(&mut chooser.show_hidden, label));
        });
    }
    if key.is_none() {
        let data = painting.data;
        line(ui, |ui| {
            sized(ui, QUALITY_LABEL, egui::Label::new("Quality:"));
            let selected = chooser.picked_quality().map_or("", |q| data[q].friendly_name());
            ui.add_enabled_ui(chooser.qualities.len() > 1, |ui| {
                egui::ComboBox::from_id_salt("chooser-quality")
                    .width(layout::QUALITY_COMBO_WIDTH as f32)
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        for (index, &quality) in chooser.qualities.iter().enumerate() {
                            let name = data[quality].friendly_name();
                            ui.selectable_value(&mut chooser.quality, index, name);
                        }
                    });
            });
        });
    }
    if role_row {
        line(ui, |ui| {
            let ingredient = egui::Checkbox::new(&mut chooser.as_ingredient, "Ingredient");
            sized(ui, ROLE[0], ingredient);
            sized(ui, ROLE[1], egui::Checkbox::new(&mut chooser.as_product, "Product"));
            if fuel_box {
                sized(ui, ROLE[2], egui::Checkbox::new(&mut chooser.as_fuel, "Fuel"));
            }
        });
    }
    if let Some(item) = key {
        let side = layout::ITEM_ICON as f32;
        let (area, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
        let (icon, badge) = item.icon_layers(painting.data);
        painting.image(ui, icon, area, Color32::WHITE);
        if let Some(badge) = badge {
            let corner = Rect::from_min_max(area.center(), area.max);
            painting.image(ui, badge, corner, Color32::WHITE);
        }
    }
    let after = (
        chooser.filter.clone(),
        chooser.name_only,
        chooser.ignore_assembler,
        chooser.show_hidden,
        (chooser.as_ingredient, chooser.as_product, chooser.as_fuel),
    );
    if before != after {
        chooser.row = 0;
    }
}

fn groups(ui: &mut Ui, chooser: &Chooser, lists: &[GroupList], painting: &mut Painting, fit: Fit, acts: &mut Vec<Act>) {
    let size = vec2(fit.width as f32, fit.groups_height as f32);
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(area, 0.0, DIM_GRAY);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(area));
    egui::ScrollArea::vertical()
        .id_salt("chooser-groups")
        .auto_shrink(false)
        .show(&mut ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ui.horizontal_wrapped(|ui| {
                let side = (fit.group_size + 2 * layout::GROUP_MARGIN) as f32;
                for (index, &group) in chooser.groups.iter().enumerate() {
                    let enabled = lists.get(index).is_some_and(|list| !list.is_empty());
                    let sense = if enabled { Sense::click() } else { Sense::hover() };
                    let (area, response) = ui.allocate_exact_size(vec2(side, side), sense);
                    let button = area.shrink(layout::GROUP_MARGIN as f32);
                    let fill = if index == chooser.selected {
                        SELECTED_GROUP
                    } else {
                        DIM_GRAY
                    };
                    ui.painter().rect_filled(button, 0.0, fill);
                    let data = painting.data;
                    let tint = if enabled {
                        Color32::WHITE
                    } else {
                        Color32::from_white_alpha(100)
                    };
                    painting.image(ui, &data[group].base.icon, button, tint);
                    if response.clicked() {
                        acts.push(Act::Group(index));
                    }
                    response.on_hover_text(name_or_dash(data[group].friendly_name()));
                }
            });
        });
}

/// One icon button; returns its response if it holds something.
fn cell(ui: &mut Ui, area: Rect, id: (i32, i32), entry: Option<Entry>, painting: &mut Painting) -> Option<Response> {
    let Some(entry) = entry else {
        let stroke = Stroke::new(1.0, Color32::GRAY);
        ui.painter().rect_stroke(area, 0.0, stroke, StrokeKind::Inside);
        return None;
    };
    let response = ui.interact(area, ui.scope_id().with(id), Sense::click());
    ui.painter().rect_filled(area, 0.0, entry.shade.color());
    let data = painting.data;
    let icon = match entry.object {
        Object::Item(item) => &data[item].base.icon,
        Object::Recipe(recipe) => &data[recipe].base.icon,
    };
    painting.image(ui, icon, area.shrink(1.0), Color32::WHITE);
    if response.hovered() {
        let stroke = Stroke::new(1.0, Color32::WHITE);
        ui.painter().rect_stroke(area, 0.0, stroke, StrokeKind::Inside);
    }
    Some(response)
}

fn recipe_tip(ctx: &egui::Context, painting: &mut Painting, recipe: RecipeId, button: Rect, abbreviate: bool) {
    let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("chooser-recipe"));
    let painter = ctx.layer_painter(layer);
    let screen = ctx.content_rect();
    let half = recipe_card_height(painting.data, recipe, abbreviate) / 2.0;
    let y = button.center().y.min(screen.bottom() - half).max(screen.top() + half);
    let data = painting.data;
    let mut icon = |icon: &Icon| painting.icon(ctx, icon);
    recipe_card(&painter, data, &mut icon, recipe, pos2(button.right(), y), abbreviate);
}

/// The icons and the scrollbar.
#[allow(clippy::too_many_arguments)]
fn icons(
    ui: &mut Ui,
    chooser: &mut Chooser,
    list: Option<&GroupList>,
    painting: &mut Painting,
    grid: IconGrid,
    width: i32,
    abbreviate: bool,
    acts: &mut Vec<Act>,
) {
    let size = vec2(width as f32, grid.height() as f32);
    let (band, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(band, 0.0, DIM_GRAY);
    let left = band.left() + ((width - grid.width()).max(0) / 2) as f32;
    let side = grid.cell as f32;

    let rows = list.map_or(0, |list| list.rows.len());
    let last = rows.saturating_sub(VISIBLE_ROWS as usize);
    if ui.rect_contains_pointer(band) {
        for event in ui.input(|i| i.events.clone()) {
            let Event::MouseWheel { unit, delta, .. } = event else {
                continue;
            };
            let steps = match unit {
                MouseWheelUnit::Point => {
                    chooser.scrolled += delta.y;
                    let steps = (chooser.scrolled / SCROLL_STEP) as i32;
                    chooser.scrolled -= steps as f32 * SCROLL_STEP;
                    steps
                }
                _ if delta.y == 0.0 => 0,
                _ => delta.y.signum() as i32,
            };
            chooser.row = chooser.row.saturating_add_signed(-steps as isize);
        }
    }

    let bar = Rect::from_min_size(
        pos2(left + side * layout::COLUMNS as f32, band.top()),
        vec2(grid.scrollbar as f32, band.height()),
    );
    let drag = ui.interact(bar, ui.scope_id().with("scrollbar"), Sense::click_and_drag());
    if last > 0
        && (drag.dragged() || drag.clicked())
        && let Some(pointer) = drag.interact_pointer_pos()
    {
        let at = ((pointer.y - bar.top()) / bar.height() * rows as f32) as usize;
        chooser.row = at.saturating_sub(VISIBLE_ROWS as usize / 2);
    }
    chooser.row = chooser.row.min(last);
    ui.painter().rect_filled(bar, 0.0, Color32::from_gray(60));
    if last > 0 {
        let step = bar.height() / rows as f32;
        let thumb = Rect::from_min_size(
            pos2(bar.left() + 2.0, bar.top() + chooser.row as f32 * step),
            vec2(bar.width() - 4.0, VISIBLE_ROWS as f32 * step),
        );
        ui.painter().rect_filled(thumb, 2.0, Color32::from_gray(180));
    }

    for row in 0..VISIBLE_ROWS {
        for column in 0..layout::COLUMNS {
            let min = pos2(left + column as f32 * side, band.top() + row as f32 * side);
            let area = Rect::from_min_size(min, vec2(side, side));
            let entry = list
                .and_then(|list| list.rows.get(chooser.row + row as usize))
                .and_then(|entries| entries.get(column as usize))
                .copied();
            let Some(response) = cell(ui, area, (row, column), entry, painting) else {
                continue;
            };
            match entry.map(|e| e.object) {
                Some(Object::Item(item)) => {
                    if response.clicked() {
                        acts.push(Act::Item(item));
                    }
                    response.on_hover_text(name_or_dash(painting.data[item].friendly_name()));
                }
                Some(Object::Recipe(recipe)) => {
                    if response.clicked() {
                        acts.push(Act::Recipe(recipe));
                    } else if response.secondary_clicked() {
                        acts.push(Act::Toggle(recipe));
                    }
                    if response.hovered() {
                        recipe_tip(ui.ctx(), painting, recipe, area, abbreviate);
                    }
                }
                None => {}
            }
        }
    }
}

fn buttons(ui: &mut Ui, chooser: &Chooser, fit: Fit, acts: &mut Vec<Act>) {
    let font = egui::FontId::proportional(fit.footer_font * 96.0 / 72.0);
    let height = fit.footer_button_height as f32;
    for row in footer(chooser) {
        let size = vec2(fit.width as f32, height);
        let (area, _) = ui.allocate_exact_size(size, Sense::hover());
        let natural: i32 = row.iter().map(|button| button.2).sum();
        // Squeezed evenly if they do not fit.
        let scale = (fit.width as f32 / natural as f32).min(1.0);
        let mut x = area.left() + (area.width() - natural as f32 * scale) / 2.0;
        for (label, pick, width) in row {
            let width = width as f32 * scale;
            let place = Rect::from_min_size(pos2(x, area.top()), vec2(width, height)).shrink(1.0);
            let text = egui::RichText::new(label).font(font.clone());
            if ui.put(place, egui::Button::new(text)).clicked() {
                acts.push(Act::Pick(pick));
            }
            x += width;
        }
    }
}

impl Choosers {
    /// Draws the open chooser over `viewer` (the canvas) and does what is clicked.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        viewer: Rect,
        document: &mut Document,
        settings: &mut SettingsStore,
        textures: &mut IconTextures,
        metrics: Metrics,
    ) {
        let Some(chooser) = &mut self.open else {
            return;
        };
        let show_unavailable = settings.get().show_unavailable;
        let abbreviate = settings.get().abbreviate_sci_packs;
        let data = document.session().data();
        let lists = chooser.refresh(data, show_unavailable);
        let fit = contents(chooser).fit(viewer.width() as i32, viewer.height() as i32);
        let anchor = chooser.anchor - viewer.min;
        let (x, y) = layout::chooser_top_left(
            (anchor.x as i32, anchor.y as i32),
            (fit.width, fit.height),
            (viewer.width() as i32, viewer.height() as i32),
        );

        let mut acts = Vec::new();
        let mut painting = Painting { data, textures };
        let area = egui::Area::new(egui::Id::unique("chooser"))
            .order(egui::Order::Middle)
            .fixed_pos(viewer.min + vec2(x as f32, y as f32))
            .show(ctx, |ui| {
                egui::Frame::new().fill(Color32::BLACK).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    ui.set_width(fit.width as f32);
                    header(ui, chooser, &mut painting, fit);
                    if let Some(grid) = fit.grid {
                        groups(ui, chooser, &lists, &mut painting, fit, &mut acts);
                        let list = lists.get(chooser.selected);
                        icons(ui, chooser, list, &mut painting, grid, fit.width, abbreviate, &mut acts);
                    }
                    buttons(ui, chooser, fit, &mut acts);
                });
            });

        let (name_only, ignore, hidden) = (chooser.name_only, chooser.ignore_assembler, chooser.show_hidden);
        let fresh = std::mem::take(&mut chooser.fresh);
        let panel = area.response.rect;
        // Not for the click that opened it, nor one in the quality dropdown.
        let dismissed = !fresh
            && !egui::Popup::is_any_open(ctx)
            && ctx.input(|i| {
                let outside = i.pointer.interact_pos().is_some_and(|pos| !panel.contains(pos));
                i.key_pressed(Key::Escape) || (i.pointer.any_pressed() && outside)
            });
        settings.update(|s| {
            s.recipe_name_only_filter = name_only;
            s.ignore_assembler_status = ignore;
            s.show_hidden = hidden;
        });
        self.remember_group(document.session().data());

        let modifiers = ctx.input(|i| i.modifiers);
        let changed = !acts.is_empty();
        for act in acts {
            let session = document.session_mut();
            let settings = settings.get();
            match act {
                Act::Group(index) => {
                    if let Some(chooser) = &mut self.open {
                        chooser.selected = index;
                        chooser.row = 0;
                    }
                    self.remember_group(session.data());
                }
                Act::Item(item) => self.pick_item(session, item, settings, metrics, modifiers.command),
                Act::Recipe(recipe) => self.pick_recipe(session, recipe, settings, metrics, modifiers.shift),
                Act::Toggle(recipe) => self.toggle_recipe(session, recipe),
                Act::Pick(pick) => self.pick(session, pick, settings, metrics, modifiers.shift),
            }
        }
        if dismissed {
            self.close();
        }
        if changed || dismissed {
            document.refresh_dirty();
            ctx.request_repaint();
        }
    }
}
