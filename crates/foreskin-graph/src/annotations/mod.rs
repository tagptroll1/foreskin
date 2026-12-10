//! Text and shape annotations (`ProductionGraphView/{Annotations,Elements/*Annotation*}`).
//! They belong to the canvas, not to the graph: the data is the saved
//! [`Annotation`], and an [`AnnotationLayer`] holds those of the open graph.

mod clipboard;
mod export;
mod geometry;
mod shape;
mod text;

use std::collections::BTreeSet;

pub use clipboard::{merge_annotations_into_fragment, read_annotations};
pub use export::{ANNOTATION_ONLY_PADDING, export_bounds, is_exportable, scaled_height, scaled_width};
pub use geometry::{Handle, MIN_SIZE, Resize};
pub use shape::{ShapeDefaults, ShapeKind, drawn_shape};
pub use text::{
    DEFAULT_PADDING, FontStyle, MAX_FONT_SIZE, MIN_BOX_HEIGHT, MIN_BOX_WIDTH, MIN_FONT_SIZE, TextAlign, TextDefaults,
    compute_resize_font_size, fit_box_to_text, measure_box_for_text, nearly_equal_font_size, new_text, set_font_size,
};

use crate::graph::Bounds;
use crate::save::Annotation;

/// The resolution graph units are pixels at.
pub const DPI: i32 = 96;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AnnotationId(u32);

/// The annotations of a graph, back to front.
#[derive(Debug, Clone, Default)]
pub struct AnnotationLayer {
    items: Vec<(AnnotationId, Annotation)>,
    next: u32,
}

/// Replaces what the C# element would not keep as it is in the file.
fn normalize(annotation: &mut Annotation) {
    match annotation {
        Annotation::Text(text) => text::normalize(text),
        Annotation::Shape(shape) => shape::normalize(shape),
    }
}

impl AnnotationLayer {
    /// The annotations of a file saved at `saved_dpi`: text boxes are scaled to ours.
    pub fn load(annotations: &[Annotation], saved_dpi: i32) -> Self {
        let mut layer = Self::default();
        let scale = if saved_dpi > 0 {
            DPI as f32 / saved_dpi as f32
        } else {
            1.0
        };
        for annotation in annotations {
            let id = layer.push(annotation.clone());
            if (scale - 1.0).abs() > 0.01
                && let Some(Annotation::Text(text)) = layer.get_mut(id)
            {
                text.width = (text.width as f32 * scale).round_ties_even() as i32;
                text.height = (text.height as f32 * scale).round_ties_even() as i32;
            }
        }
        layer
    }

    /// Adds `annotation` in front of the others.
    pub fn push(&mut self, mut annotation: Annotation) -> AnnotationId {
        normalize(&mut annotation);
        self.next += 1;
        let id = AnnotationId(self.next);
        self.items.push((id, annotation));
        id
    }

    pub fn remove(&mut self, id: AnnotationId) -> Option<Annotation> {
        let index = self.items.iter().position(|item| item.0 == id)?;
        Some(self.items.remove(index).1)
    }

    pub fn get(&self, id: AnnotationId) -> Option<&Annotation> {
        self.items.iter().find(|item| item.0 == id).map(|item| &item.1)
    }

    pub fn get_mut(&mut self, id: AnnotationId) -> Option<&mut Annotation> {
        self.items.iter_mut().find(|item| item.0 == id).map(|item| &mut item.1)
    }

    pub fn contains(&self, id: AnnotationId) -> bool {
        self.get(id).is_some()
    }

    /// Back to front.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (AnnotationId, &Annotation)> {
        self.items.iter().map(|(id, annotation)| (*id, annotation))
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// The annotations as saved.
    pub fn to_vec(&self) -> Vec<Annotation> {
        self.items.iter().map(|item| item.1.clone()).collect()
    }

    /// Those among `ids`, back to front.
    pub fn selected(&self, ids: &BTreeSet<AnnotationId>) -> Vec<Annotation> {
        self.iter()
            .filter(|(id, _)| ids.contains(id))
            .map(|(_, annotation)| annotation.clone())
            .collect()
    }

    /// The area of a full graph image: `graph` and every annotation.
    pub fn export_bounds(&self, graph: Bounds) -> Bounds {
        export_bounds(graph, self.iter().map(|(_, annotation)| annotation.bounds()))
    }
}

#[cfg(test)]
mod tests;
