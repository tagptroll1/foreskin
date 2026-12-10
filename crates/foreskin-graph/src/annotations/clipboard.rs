//! The annotations inside graph clipboard JSON (`AnnotationClipboardCodec`).

use serde_json::Value;

use crate::save::{Annotation, annotations_from_root};

/// The annotations of `json`; `None` if it holds none or is not JSON.
pub fn read_annotations(json: &str) -> Option<Vec<Annotation>> {
    annotations_from_root(&serde_json::from_str::<Value>(json).ok()?)
}

/// `fragment` with an `Annotations` array; unchanged if it is not a JSON object.
pub fn merge_annotations_into_fragment(fragment: &str, annotations: &[Annotation]) -> String {
    let Ok(Value::Object(mut root)) = serde_json::from_str::<Value>(fragment) else {
        return fragment.to_string();
    };
    // Not by way of `Value`: Foreman wants "Type" to stay the first property.
    let Ok(list) = serde_json::to_string(annotations) else {
        return fragment.to_string();
    };
    // Appended as text, so the fragment keeps its property order too; only one that has the
    // array already is written anew.
    let base = if root.remove("Annotations").is_some() {
        Value::Object(root.clone()).to_string()
    } else {
        fragment.trim_end().to_string()
    };
    let Some(open) = base.strip_suffix('}') else {
        return fragment.to_string();
    };
    let comma = if root.is_empty() { "" } else { "," };
    format!("{open}{comma}\"Annotations\":{list}}}")
}
