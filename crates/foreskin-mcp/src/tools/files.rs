//! Presets and graph files: `list_presets`, `new_graph`, `open_graph`, `save_graph`.

use std::fs;
use std::path::{Path, PathBuf};

use foreskin_app::document::{Document, with_extension};
use foreskin_app::loading::mismatches;
use foreskin_app::presets::select::test_document;
use foreskin_graph::save::read_viewer;
use serde_json::json;

use super::view::rate_unit_label;
use crate::args::Args;
use crate::server::{OpenGraph, Server, ToolResult};

pub(super) fn list_presets(server: &Server) -> ToolResult {
    let names: Vec<&str> = server.presets().iter().map(|preset| preset.name.as_str()).collect();
    Ok(json!({
        "presets": names,
        "current": server.settings.current_preset_name,
        "open_graph_preset": server.graph.as_ref().map(|open| open.preset.as_str()),
    }))
}

pub(super) fn new_graph(server: &mut Server, args: Args) -> ToolResult {
    let (preset, notice) = server.find_preset(args.str("preset")?)?;
    let data = server.data_for(&preset)?;
    let document = Document::new(data, &server.settings, false);
    let unit = rate_unit_label(document.session().graph().rate_unit);
    server.install(OpenGraph {
        document,
        preset: preset.name.clone(),
        pristine: true,
    });
    Ok(json!({
        "preset": preset.name,
        "rate_unit": unit,
        "warnings": notice.into_iter().collect::<Vec<_>>(),
    }))
}

/// Relative paths are taken from the server's working directory.
fn absolute(path: &str) -> Result<PathBuf, String> {
    std::path::absolute(path).map_err(|error| format!("Bad path '{path}': {error}"))
}

pub(super) fn open_graph(server: &mut Server, args: Args) -> ToolResult {
    let path = absolute(args.required_str("path")?)?;
    let json = fs::read_to_string(&path).map_err(|error| format!("Could not read '{}': {error}", path.display()))?;
    let saved =
        read_viewer(&json).map_err(|error| format!("'{}' is not a Foreskin graph file: {error}", path.display()))?;
    let (preset, notice) = server.find_preset(args.str("preset")?)?;
    let mut warnings: Vec<String> = notice.into_iter().collect();
    let name = &preset.name;
    match test_document(&preset, &saved) {
        Ok(errors) => {
            for line in mismatches(&errors) {
                warnings.push(format!("Preset '{name}' does not match the graph file, {line}"));
            }
        }
        Err(error) => warnings.push(format!("Could not compare preset '{name}': {error}")),
    }
    // Not `data_for`: loading the file can still fail, and then the open graph, with its
    // unsaved changes, must survive.
    let data = server.spare_or_load(&preset)?;
    let mut document = Document::open(data, &server.settings, false, path.clone(), &saved)
        .map_err(|error| format!("Error loading file '{}': {error:#}", path.display()))?;
    warnings.extend(document.take_plan_warning());
    let graph = document.session().graph();
    let (nodes, links) = (graph.nodes().count(), graph.links().count());
    let unit = rate_unit_label(graph.rate_unit);
    server.install(OpenGraph {
        document,
        preset: preset.name.clone(),
        pristine: false,
    });
    Ok(json!({
        "path": path.display().to_string(),
        "preset": preset.name,
        "rate_unit": unit,
        "nodes": nodes,
        "links": links,
        "warnings": warnings,
    }))
}

pub(super) fn save_graph(server: &mut Server, args: Args) -> ToolResult {
    let path = match args.str("path")? {
        Some(path) => with_extension(absolute(path)?),
        None => server
            .graph()?
            .document
            .path()
            .map(Path::to_path_buf)
            .ok_or("This graph has no file yet: give 'path'.")?,
    };
    let open = server.graph_mut()?;
    open.document.save(path.clone()).map_err(|error| format!("{error:#}"))?;
    Ok(json!({"path": path.display().to_string()}))
}
