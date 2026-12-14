//! A directory of `.ftemplate` files, one template each. The directory is the app's choice.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::file::{self, FileError};
use crate::model::Template;

const EXTENSION: &str = "ftemplate";

#[derive(Debug, Error)]
pub enum LibraryError {
    #[error("{0}")]
    File(#[from] FileError),
    #[error("template file error: {0}")]
    Io(#[from] io::Error),
    #[error("not a template file name: {0}")]
    Stem(String),
}

/// A template with the file stem it is kept under.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub stem: String,
    pub template: Template,
}

#[derive(Debug, Clone)]
pub struct Library {
    dir: PathBuf,
}

/// Lowercase, every run of other characters becomes one `-`, no `-` at the ends. A name with
/// nothing left gives "template".
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        "template".into()
    } else {
        trimmed.into()
    }
}

impl Library {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn path(&self, stem: &str) -> Result<PathBuf, LibraryError> {
        let plain = !stem.is_empty() && !stem.starts_with('.') && !stem.contains(['/', '\\']);
        if !plain {
            return Err(LibraryError::Stem(stem.into()));
        }
        Ok(self.dir.join(format!("{stem}.{EXTENSION}")))
    }

    /// Every readable template sorted by name; broken files are skipped with a warning.
    pub fn list(&self) -> Result<Vec<Entry>, LibraryError> {
        let reader = match fs::read_dir(&self.dir) {
            Ok(reader) => reader,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error.into()),
        };
        let mut entries = Vec::new();
        for item in reader {
            let path = item?.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some(EXTENSION) {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
                continue;
            };
            match self.load(stem) {
                Ok(template) => entries.push(Entry {
                    stem: stem.into(),
                    template,
                }),
                Err(error) => log::warn!("Skipping template {}: {error}", path.display()),
            }
        }
        entries.sort_by(|a, b| (&a.template.name, &a.stem).cmp(&(&b.template.name, &b.stem)));
        Ok(entries)
    }

    pub fn load(&self, stem: &str) -> Result<Template, LibraryError> {
        let json = fs::read_to_string(self.path(stem)?)?;
        Ok(file::from_json(&json)?)
    }

    /// Saves under a stem from the name that no file has yet (`-2`, `-3`, ... on a clash).
    pub fn save(&self, template: &Template) -> Result<String, LibraryError> {
        let base = slug(&template.name);
        let mut stem = base.clone();
        let mut n = 2;
        while self.path(&stem)?.exists() {
            stem = format!("{base}-{n}");
            n += 1;
        }
        self.save_as(&stem, template)?;
        Ok(stem)
    }

    /// Writes over the file of `stem`, unless that was made by a newer Foreskin.
    pub fn save_as(&self, stem: &str, template: &Template) -> Result<(), LibraryError> {
        let path = self.path(stem)?;
        if let Ok(existing) = fs::read_to_string(&path) {
            file::check_version(&existing).or_else(|error| match error {
                FileError::Newer(_) => Err(error),
                FileError::Json(_) => Ok(()),
            })?;
        }
        let json = file::to_json(template)?;
        fs::create_dir_all(&self.dir)?;
        let temp = self.dir.join(format!(".{stem}.{EXTENSION}.tmp"));
        let written = fs::write(&temp, json).and_then(|()| fs::rename(&temp, &path));
        if written.is_err() {
            let _ = fs::remove_file(&temp);
        }
        Ok(written?)
    }

    pub fn delete(&self, stem: &str) -> Result<(), LibraryError> {
        Ok(fs::remove_file(self.path(stem)?)?)
    }

    /// Changes the name, keeps the stem.
    pub fn rename(&self, stem: &str, new_name: &str) -> Result<(), LibraryError> {
        let mut template = self.load(stem)?;
        template.name = new_name.into();
        self.save_as(stem, &template)
    }
}

#[cfg(test)]
mod tests;
