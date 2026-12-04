//! Lenient accessors for export JSON (`PresetJson.cs`): a missing property, `null` or a value
//! of the wrong type all read as absent.

use serde_json::Value;

/// The non-null property `key` of an object.
pub fn get<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    node.as_object()?.get(key).filter(|value| !value.is_null())
}

/// Strings, and the text of numbers and booleans.
pub fn string_value(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }
}

pub fn string(node: &Value, key: &str) -> Option<String> {
    get(node, key).and_then(string_value)
}

/// Numbers; fractions are truncated.
pub fn int(node: &Value, key: &str) -> Option<i32> {
    get(node, key).and_then(int_value)
}

pub fn int_value(value: &Value) -> Option<i32> {
    match value.as_i64().and_then(|v| i32::try_from(v).ok()) {
        Some(v) => Some(v),
        None => value.as_f64().map(|v| v as i32),
    }
}

pub fn double(node: &Value, key: &str) -> Option<f64> {
    get(node, key).and_then(Value::as_f64)
}

/// `node[outer][key]` as a number.
pub fn nested_double(node: &Value, outer: &str, key: &str) -> Option<f64> {
    get(node, outer).and_then(|inner| double(inner, key))
}

pub fn boolean(node: &Value, key: &str) -> Option<bool> {
    get(node, key).and_then(Value::as_bool)
}

/// The non-null elements of an array; nothing for anything else.
pub fn elements(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten().filter(|v| !v.is_null())
}

/// The elements of the array property `key`.
pub fn array<'a>(node: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> + use<'a> {
    get(node, key).into_iter().flat_map(elements)
}

/// The string elements of the array property `key`.
pub fn strings<'a>(node: &'a Value, key: &str) -> impl Iterator<Item = String> + use<'a> {
    array(node, key).filter_map(string_value)
}

fn index_by_name(items: &[Value], name: Option<&str>) -> Option<usize> {
    let name = name?;
    items
        .iter()
        .position(|item| string(item, "name").as_deref() == Some(name))
}

/// Applies a custom `.json` on top of an export: array entries replace the properties of the
/// entry with the same name, or are appended.
pub fn merge_preset_overlay(base: &mut Value, overlay: &Value) {
    let (Some(base), Some(overlay)) = (base.as_object_mut(), overlay.as_object()) else {
        return;
    };
    for (group, custom) in overlay {
        let Some(custom) = custom.as_array() else {
            continue;
        };
        let slot = base.entry(group.clone()).or_insert(Value::Null);
        if slot.is_null() {
            *slot = Value::Array(Vec::new());
        }
        // A non-array in the export cannot take entries.
        let Some(items) = slot.as_array_mut() else {
            continue;
        };
        for entry in custom {
            let Some(properties) = entry.as_object() else {
                continue;
            };
            let found = index_by_name(items, string(entry, "name").as_deref());
            let Some(at) = found else {
                items.push(entry.clone());
                continue;
            };
            if let Some(target) = items[at].as_object_mut() {
                for (key, value) in properties {
                    target.insert(key.clone(), value.clone());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn accessors_ignore_wrong_types() {
        let node = json!({"s": "a", "n": 3, "f": 2.75, "b": true, "z": null, "list": ["x", null, 1]});
        assert_eq!(string(&node, "n").as_deref(), Some("3"));
        assert_eq!(string(&node, "b").as_deref(), Some("true"));
        assert_eq!(int(&node, "f"), Some(2));
        assert_eq!(double(&node, "n"), Some(3.0));
        assert_eq!(double(&node, "s"), None);
        assert_eq!(boolean(&node, "n"), None);
        assert!(get(&node, "z").is_none());
        assert_eq!(strings(&node, "list").collect::<Vec<_>>(), ["x", "1"]);
        assert_eq!(array(&node, "s").count(), 0);
    }

    #[test]
    fn overlay_replaces_properties_by_name_and_appends() {
        let mut base = json!({"items": [{"name": "a", "x": 1, "y": 2}]});
        let overlay = json!({
            "items": [{"name": "a", "x": 5}, {"name": "b"}, {"name": "b", "x": 7}],
            "modules": [{"name": "m"}],
            "ignored": 3
        });
        merge_preset_overlay(&mut base, &overlay);
        assert_eq!(
            base,
            json!({"items": [{"name": "a", "x": 5, "y": 2}, {"name": "b", "x": 7}], "modules": [{"name": "m"}]})
        );
    }
}
