//! What the export mod prints, cut into its sections (`PresetImportForm.ProcessPreset`).

use serde_json::{Map, Value};

use super::ImportError;
use crate::load::json;

/// The parsed output of an export run.
#[derive(Debug, Clone)]
pub struct Export {
    /// The preset data (`.pjson`), with localised names filled in.
    pub data: Value,
    /// Icon descriptions per object group, for the icon cache.
    pub icons: Value,
}

/// The lines between `<<<START-EXPORT-{tag}>>>` and `<<<END-EXPORT-{tag}>>>`. C# cuts two
/// characters (`\r\n`) around them; Linux prints `\n` only.
pub fn section<'a>(output: &'a str, tag: &str) -> Option<&'a str> {
    let start = format!("<<<START-EXPORT-{tag}>>>");
    let end = format!("<<<END-EXPORT-{tag}>>>");
    let body = &output[output.find(&start)? + start.len()..];
    let body = body
        .strip_prefix("\r\n")
        .or_else(|| body.strip_prefix('\n'))
        .unwrap_or(body);
    let body = &body[..body.find(&end)?];
    Some(
        body.strip_suffix("\r\n")
            .or_else(|| body.strip_suffix('\n'))
            .unwrap_or(body),
    )
}

/// The names behind the `lid` keys (`$0`, `$1`, ...): the `LN` section holds, per key, the
/// translation between two `<#~#>` markers.
pub fn localised_names(section: &str) -> Vec<String> {
    let text = section.replace(['\n', '\r'], "").replace("<#~#>", "\n");
    let parts: Vec<&str> = text.split('\n').collect();
    (0..parts.len() / 2)
        .map(|i| parts[i * 2 + 1].replace("Unknown key: \"", "").replace('"', ""))
        .collect()
}

fn parse_object(text: &str, what: &str) -> Result<Value, ImportError> {
    let value: Value = serde_json::from_str(text).map_err(|e| ImportError::Parse(format!("{what}: {e}")))?;
    if value.is_object() {
        Ok(value)
    } else {
        Err(ImportError::Parse(format!("{what}: the root is not an object")))
    }
}

fn localise(entry: &mut Map<String, Value>, names: &[String]) -> Result<(), ImportError> {
    let Some(key) = entry.get("lid").and_then(json::string_value) else {
        return Ok(());
    };
    let index = key.strip_prefix('$').and_then(|n| n.parse::<usize>().ok());
    let name = index.and_then(|i| names.get(i));
    let name = name.ok_or_else(|| ImportError::Parse(format!("no localised name for \"{key}\"")))?;
    entry.insert("localised_name".into(), Value::String(name.clone()));
    entry.shift_remove("lid");
    Ok(())
}

/// Parses the output of an export run that did not crash.
pub fn parse_export(output: &str) -> Result<Export, ImportError> {
    if !output.contains("<<<END-EXPORT-P1>>>") || !output.contains("<<<END-EXPORT-P2>>>") {
        return Err(if output.contains("temp-save.zip does not exist") {
            ImportError::TestSaveNotLoaded
        } else {
            ImportError::ModConflict
        });
    }
    let cut =
        |tag: &str| section(output, tag).ok_or_else(|| ImportError::Parse(format!("section {tag} is incomplete")));
    let names = localised_names(cut("LN")?);
    let icons = parse_object(cut("P1")?, "icon data")?;
    let mut data = parse_object(cut("P2")?, "preset data")?;

    let groups = data.as_object_mut().into_iter().flat_map(|g| g.values_mut());
    for entries in groups.filter_map(Value::as_array_mut) {
        for entry in entries.iter_mut().filter_map(Value::as_object_mut) {
            localise(entry, &names)?;
        }
    }
    Ok(Export { data, icons })
}
