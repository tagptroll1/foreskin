//! The annotation properties windows (`TextPropertiesForm`, `ShapePropertiesForm`): changes
//! show on the canvas at once, OK keeps them as the defaults for new annotations and Cancel
//! takes them back.

mod view;

use eframe::egui;
use foreskin_graph::annotations::AnnotationLayer;
use foreskin_graph::save::Annotation;

use crate::canvas::annotations::{PropertiesRequest, color_to_argb};
use crate::document::Document;
use crate::settings::store::{Settings, SettingsStore};

/// The range of the "Border Width" input.
const MAX_BORDER_WIDTH: i32 = 20;

/// An open window.
#[derive(Debug, Clone)]
struct Open {
    request: PropertiesRequest,
    /// For Cancel.
    original: Annotation,
    /// The "No fill" check box of a shape.
    no_fill: bool,
    /// Frames drawn: the text input takes the focus, then selects its text.
    frames: u8,
}

#[derive(Debug, Default)]
pub struct PropertiesWindow {
    open: Option<Open>,
}

impl PropertiesWindow {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Closes without touching anything, for another document.
    pub fn discard(&mut self) {
        self.open = None;
    }

    pub fn open(&mut self, layer: &mut AnnotationLayer, request: PropertiesRequest) {
        let Some(annotation) = layer.get_mut(request.id) else {
            return;
        };
        let original = annotation.clone();
        let mut no_fill = false;
        if let Annotation::Shape(shape) = annotation {
            shape.border_width = shape.border_width.clamp(0, MAX_BORDER_WIDTH);
            no_fill = shape.fill_color.a == 0;
        }
        self.open = Some(Open {
            request,
            original,
            no_fill,
            frames: 0,
        });
    }

    /// Draws the open window. Returns the id of a new annotation once OK keeps it.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        document: &mut Document,
        settings: &mut SettingsStore,
    ) -> Option<PropertiesRequest> {
        let open = self.open.as_mut()?;
        let id = open.request.id;
        let Some(annotation) = document.annotations_mut().get_mut(id) else {
            self.open = None;
            return None;
        };
        let accepted = view::show(ctx, annotation, open);
        open.frames = open.frames.saturating_add(1);
        let accepted = accepted?;
        let open = self.open.take()?;
        let kept = if accepted {
            if let Some(annotation) = document.annotations().get(id) {
                settings.update(|settings| save_defaults(settings, annotation));
            }
            open.request.new.then_some(open.request)
        } else {
            cancel(document.annotations_mut(), open.request, open.original);
            None
        };
        document.refresh_dirty();
        ctx.request_repaint();
        kept
    }
}

/// Cancel: a new annotation goes, another gets its old look back.
fn cancel(layer: &mut AnnotationLayer, request: PropertiesRequest, original: Annotation) {
    if request.new {
        layer.remove(request.id);
    } else if let Some(annotation) = layer.get_mut(request.id) {
        *annotation = original;
    }
}

/// `SaveDefaults`: the next new annotation looks like this one.
fn save_defaults(settings: &mut Settings, annotation: &Annotation) {
    match annotation {
        Annotation::Text(text) => {
            settings.annot_text_font_family = text.font_family.clone();
            settings.annot_text_font_size = text.font_size.to_string();
            settings.annot_text_font_style = text.font_style;
            settings.annot_text_color_argb = color_to_argb(text.text_color);
            settings.annot_text_back_color_argb = color_to_argb(text.back_color);
            settings.annot_text_align = text.text_align;
        }
        Annotation::Shape(shape) => {
            settings.annot_shape_type = i32::from(shape.shape_type == "Ellipse");
            settings.annot_shape_fill_color_argb = color_to_argb(shape.fill_color);
            settings.annot_shape_border_color_argb = color_to_argb(shape.border_color);
            settings.annot_shape_border_width = shape.border_width;
        }
    }
}

#[cfg(test)]
mod tests;
