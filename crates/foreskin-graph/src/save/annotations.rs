//! Canvas annotations as data (`AnnotationSaveData.cs`, `AnnotationJson.cs`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::stj::number;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct ColorData {
    #[serde(deserialize_with = "number")]
    pub a: u8,
    #[serde(deserialize_with = "number")]
    pub r: u8,
    #[serde(deserialize_with = "number")]
    pub g: u8,
    #[serde(deserialize_with = "number")]
    pub b: u8,
}

impl ColorData {
    pub const fn new(a: u8, r: u8, g: u8, b: u8) -> Self {
        Self { a, r, g, b }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "Type")]
pub enum Annotation {
    Text(TextAnnotation),
    Shape(ShapeAnnotation),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct TextAnnotation {
    pub text: String,
    pub font_family: String,
    #[serde(deserialize_with = "number")]
    pub font_size: f32,
    /// `System.Drawing.FontStyle` bits.
    #[serde(deserialize_with = "number")]
    pub font_style: i32,
    pub text_color: ColorData,
    pub back_color: ColorData,
    #[serde(deserialize_with = "number")]
    pub text_align: i32,
    #[serde(deserialize_with = "number")]
    pub x: i32,
    #[serde(deserialize_with = "number")]
    pub y: i32,
    #[serde(deserialize_with = "number")]
    pub width: i32,
    #[serde(deserialize_with = "number")]
    pub height: i32,
}

impl Default for TextAnnotation {
    fn default() -> Self {
        Self {
            text: String::new(),
            font_family: "Segoe UI".to_string(),
            font_size: 14.0,
            font_style: 0,
            text_color: ColorData::new(255, 0, 0, 0),
            back_color: ColorData::new(0, 255, 255, 255),
            text_align: 1,
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct ShapeAnnotation {
    pub shape_type: String,
    pub fill_color: ColorData,
    pub border_color: ColorData,
    #[serde(deserialize_with = "number")]
    pub border_width: i32,
    #[serde(deserialize_with = "number")]
    pub x: i32,
    #[serde(deserialize_with = "number")]
    pub y: i32,
    #[serde(deserialize_with = "number")]
    pub width: i32,
    #[serde(deserialize_with = "number")]
    pub height: i32,
}

impl Default for ShapeAnnotation {
    fn default() -> Self {
        Self {
            shape_type: "Rectangle".to_string(),
            fill_color: ColorData::new(80, 80, 160, 255),
            border_color: ColorData::new(255, 60, 120, 220),
            border_width: 2,
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        }
    }
}

/// `None` for an entry that is not a known annotation.
pub fn annotation_from_value(value: &Value) -> Option<Annotation> {
    Annotation::deserialize(value).ok()
}

/// The known annotations among `values`.
pub fn annotations_from_values(values: &[Value]) -> Vec<Annotation> {
    values.iter().filter_map(annotation_from_value).collect()
}

/// The annotations of the `Annotations` array of `root`; `None` if there are none.
pub fn annotations_from_root(root: &Value) -> Option<Vec<Annotation>> {
    let list = annotations_from_values(root.get("Annotations")?.as_array()?);
    (!list.is_empty()).then_some(list)
}

pub fn annotation_to_value(annotation: &Annotation) -> Option<Value> {
    serde_json::to_value(annotation).ok()
}

pub fn annotations_to_values(annotations: &[Annotation]) -> Vec<Value> {
    annotations.iter().filter_map(annotation_to_value).collect()
}
