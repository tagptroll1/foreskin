//! The `.ftemplate` file: `{"version": 1, "name": ..., "entities": [...], "prototypes": {...},
//! "repeat": {...}|null}`. Fields a later version adds are ignored on read; a file of a later
//! version number is refused (and so never overwritten).

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::model::Template;

pub const VERSION: u32 = 1;

#[derive(Debug, Error)]
pub enum FileError {
    #[error("not a template file: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Made by a newer Foreskin")]
    Newer(u32),
}

#[derive(Deserialize)]
struct Header {
    version: u32,
}

#[derive(Serialize)]
struct Written<'a> {
    version: u32,
    #[serde(flatten)]
    template: &'a Template,
}

pub fn to_json(template: &Template) -> Result<String, FileError> {
    let written = Written {
        version: VERSION,
        template,
    };
    Ok(serde_json::to_string_pretty(&written)?)
}

/// Only the version number: `Err(Newer)` for a file of a later version.
pub fn check_version(json: &str) -> Result<(), FileError> {
    let header: Header = serde_json::from_str(json)?;
    if header.version > VERSION {
        return Err(FileError::Newer(header.version));
    }
    Ok(())
}

pub fn from_json(json: &str) -> Result<Template, FileError> {
    check_version(json)?;
    Ok(serde_json::from_str(json)?)
}
