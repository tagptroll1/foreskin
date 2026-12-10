//! The widgets of the properties windows.

use eframe::egui::{self, Color32, Event, Key, Modifiers};
use foreskin_graph::annotations::{
    FontStyle, MAX_FONT_SIZE, MIN_FONT_SIZE, ShapeKind, TextAlign, fit_box_to_text, set_font_size,
};
use foreskin_graph::save::{Annotation, ColorData, ShapeAnnotation, TextAnnotation};

use super::{MAX_BORDER_WIDTH, Open};
use crate::canvas::annotations::measure;

/// Draws the window of `annotation`. `Some(true)` once OK is chosen, `Some(false)` for
/// Cancel.
pub(super) fn show(ctx: &egui::Context, annotation: &mut Annotation, open: &mut Open) -> Option<bool> {
    let title = match annotation {
        Annotation::Text(_) => "Text Properties",
        Annotation::Shape(_) => "Shape Properties",
    };
    let response = egui::Modal::new(egui::Id::unique("annotation-properties"))
        // The canvas behind shows the changes.
        .backdrop_color(Color32::TRANSPARENT)
        .show(ctx, |ui| {
            ui.set_width(300.0);
            ui.strong(title);
            ui.separator();
            match annotation {
                Annotation::Text(text) => text_fields(ui, text, open.frames),
                Annotation::Shape(shape) => shape_fields(ui, shape, &mut open.no_fill),
            }
            ui.separator();
            ui.horizontal(|ui| {
                let ok = ui.button("OK").clicked();
                let cancel = ui.button("Cancel").clicked();
                (ok, cancel)
            })
            .inner
        });
    let (ok, cancel) = response.inner;
    // A click outside does not close a modal form.
    let escape = response.should_close() && !response.backdrop_response.clicked();
    let enter = !response.any_popup_open && ctx.input(|i| i.key_pressed(Key::Enter));
    if cancel || escape {
        Some(false)
    } else if ok || enter {
        Some(true)
    } else {
        None
    }
}

/// A colour button; the colour picked is opaque, as from a `ColorDialog`.
fn color_button(ui: &mut egui::Ui, color: &mut ColorData, keep_alpha: bool) {
    let mut rgb = [color.r, color.g, color.b];
    if ui.color_edit_button_srgb(&mut rgb).changed() {
        let alpha = if keep_alpha { color.a } else { 255 };
        *color = ColorData::new(alpha, rgb[0], rgb[1], rgb[2]);
    }
}

fn text_fields(ui: &mut egui::Ui, text: &mut TextAnnotation, frames: u8) {
    ui.label("Label Text:");
    // Select everything once the input has the focus.
    if frames == 1 {
        ui.input_mut(|i| {
            i.events.push(Event::Key {
                key: Key::A,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::COMMAND,
            });
        });
    }
    let input = ui.text_edit_singleline(&mut text.text);
    if frames == 0 {
        input.request_focus();
    }
    let mut refit = input.changed();

    ui.horizontal(|ui| {
        ui.label("Font:");
        let mut preview = format!("{}, {}pt", text.font_family, text.font_size as i32);
        if text.font_style & FontStyle::BOLD != 0 {
            preview.push_str(" Bold");
        }
        if text.font_style & FontStyle::ITALIC != 0 {
            preview.push_str(" Italic");
        }
        ui.label(preview);
    });
    ui.horizontal(|ui| {
        let mut size = text.font_size;
        let drag = egui::DragValue::new(&mut size)
            .range(MIN_FONT_SIZE..=MAX_FONT_SIZE)
            .suffix("pt");
        if ui.add(drag).changed() {
            set_font_size(text, size);
            refit = true;
        }
        for (label, bit) in [
            ("Bold", FontStyle::BOLD),
            ("Italic", FontStyle::ITALIC),
            ("Underline", FontStyle::UNDERLINE),
            ("Strikeout", FontStyle::STRIKEOUT),
        ] {
            let mut on = text.font_style & bit != 0;
            if ui.checkbox(&mut on, label).changed() {
                text.font_style ^= bit;
                refit = true;
            }
        }
    });

    ui.horizontal(|ui| {
        ui.label("Alignment:");
        let mut align = TextAlign::from_index(text.text_align);
        ui.radio_value(&mut align, TextAlign::Near, "Left");
        ui.radio_value(&mut align, TextAlign::Center, "Center");
        ui.radio_value(&mut align, TextAlign::Far, "Right");
        text.text_align = align.index();
    });
    ui.horizontal(|ui| {
        ui.label("Text Colour:");
        color_button(ui, &mut text.text_color, false);
    });
    let mut transparent = text.back_color.a == 0;
    ui.horizontal(|ui| {
        ui.label("Background:");
        ui.add_enabled_ui(!transparent, |ui| color_button(ui, &mut text.back_color, false));
    });
    if ui.checkbox(&mut transparent, "Transparent background").changed() {
        let c = text.back_color;
        text.back_color = if transparent {
            // `Color.Transparent`.
            ColorData::new(0, 255, 255, 255)
        } else {
            ColorData::new(255, c.r, c.g, c.b)
        };
    }

    if refit {
        let ctx = ui.ctx().clone();
        fit_box_to_text(text, |text| measure(&ctx, text));
    }
}

fn shape_fields(ui: &mut egui::Ui, shape: &mut ShapeAnnotation, no_fill: &mut bool) {
    ui.horizontal(|ui| {
        ui.label("Shape Type:");
        let mut kind = ShapeKind::from_name(&shape.shape_type);
        egui::ComboBox::from_id_salt("shape-type")
            .selected_text(kind.name())
            .show_ui(ui, |ui| {
                for choice in [ShapeKind::Rectangle, ShapeKind::Ellipse] {
                    ui.selectable_value(&mut kind, choice, choice.name());
                }
            });
        shape.shape_type = kind.name().to_string();
    });
    ui.horizontal(|ui| {
        ui.label("Fill Colour:");
        ui.add_enabled_ui(!*no_fill, |ui| color_button(ui, &mut shape.fill_color, true));
        if ui.checkbox(no_fill, "No fill").changed() {
            shape.fill_color.a = if *no_fill { 0 } else { 255 };
        }
    });
    ui.horizontal(|ui| {
        ui.label(format!("Opacity: {}", shape.fill_color.a));
        let slider = egui::Slider::new(&mut shape.fill_color.a, 0..=255).show_value(false);
        ui.add_enabled(!*no_fill, slider);
    });
    ui.horizontal(|ui| {
        ui.label("Border Colour:");
        color_button(ui, &mut shape.border_color, false);
    });
    ui.horizontal(|ui| {
        ui.label("Border Width:");
        let range = 0..=MAX_BORDER_WIDTH;
        ui.add(egui::DragValue::new(&mut shape.border_width).range(range));
    });
}
