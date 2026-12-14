//! Where bundled assets and user files live (`docs/architecture.md`, "Files on disk").

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::Context;
use directories::ProjectDirs;
use foreskin_data::load::Preset;

pub const ASSETS_ENV: &str = "FORESKIN_ASSETS";

/// The asset directory: `env` if set, else the executable's folder if it has `presets/`, else
/// `<exe dir>/../share/foreskin`, else the repository's `assets` (dev builds).
pub fn resolve_assets(env: Option<PathBuf>, exe_dir: Option<&Path>, manifest_dir: &Path) -> Option<PathBuf> {
    if let Some(dir) = env.filter(|dir| !dir.as_os_str().is_empty()) {
        return Some(dir);
    }
    let installed = exe_dir.into_iter().flat_map(|dir| {
        let share = dir.parent().map(|parent| parent.join("share").join("foreskin"));
        std::iter::once(dir.to_path_buf()).chain(share)
    });
    let repository = manifest_dir
        .parent()
        .and_then(Path::parent)
        .map(|root| root.join("assets"));
    installed.chain(repository).find(|dir| dir.join("presets").is_dir())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserPaths {
    pub settings: PathBuf,
    pub presets: PathBuf,
    pub saves: PathBuf,
    /// Where "Export Image" starts.
    pub exports: PathBuf,
    pub log: PathBuf,
    /// The template library, one `.ftemplate` file each.
    pub templates: PathBuf,
}

impl UserPaths {
    pub fn new(config_dir: &Path, data_dir: &Path) -> Self {
        Self {
            settings: config_dir.join("settings.json"),
            presets: data_dir.join("presets"),
            saves: data_dir.join("Saved Graphs"),
            exports: data_dir.join("Exported Graphs"),
            log: data_dir.join("foreskin.log"),
            templates: data_dir.join("templates"),
        }
    }

    pub fn system() -> anyhow::Result<Self> {
        let dirs = ProjectDirs::from("", "", "Foreskin").context("no home directory")?;
        Ok(Self::new(dirs.config_dir(), dirs.data_dir()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub assets: PathBuf,
    pub user: UserPaths,
}

impl AppPaths {
    pub fn resolve(user: UserPaths) -> anyhow::Result<Self> {
        let env = std::env::var_os(ASSETS_ENV).map(PathBuf::from);
        let exe = std::env::current_exe().ok();
        let assets = resolve_assets(
            env,
            exe.as_deref().and_then(Path::parent),
            Path::new(env!("CARGO_MANIFEST_DIR")),
        )
        .context("the Foreskin assets were not found; set FORESKIN_ASSETS")?;
        Ok(Self { assets, user })
    }

    pub fn graphics(&self) -> PathBuf {
        self.assets.join("graphics")
    }

    pub fn presets(&self) -> Vec<Preset> {
        list_presets(&self.assets.join("presets"), &self.user.presets)
    }
}

/// Bundled and user presets sorted by name; a user preset hides a bundled one of its name.
/// Like C#, an export only counts with its icon cache next to it.
pub fn list_presets(bundled: &Path, user: &Path) -> Vec<Preset> {
    let mut presets = BTreeMap::new();
    for dir in [bundled, user] {
        // A missing directory holds no presets.
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let file = entry.file_name();
            let Some(file) = file.to_str() else {
                continue;
            };
            let name = file.strip_suffix(".pjson").or_else(|| file.strip_suffix(".pjson.zst"));
            let Some(name) = name else {
                continue;
            };
            let preset = Preset::new(name, dir);
            if preset.icon_cache_path().is_file() {
                presets.insert(name.to_string(), preset);
            }
        }
    }
    presets.into_values().collect()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn make(dir: &Path) -> PathBuf {
        fs::create_dir_all(dir).unwrap();
        dir.to_path_buf()
    }

    #[test]
    fn assets_resolution_order() {
        let root = tempfile::tempdir().unwrap();
        let exe = make(&root.path().join("install/bin"));
        let share = root.path().join("install/share/foreskin");
        let manifest = make(&root.path().join("repo/crates/foreskin-app"));
        let repo = root.path().join("repo/assets");
        let resolve = |env: Option<&str>| resolve_assets(env.map(PathBuf::from), Some(&exe), &manifest);

        assert_eq!(resolve(None), None);
        make(&repo.join("presets"));
        assert_eq!(resolve(None), Some(repo));
        make(&share.join("presets"));
        assert_eq!(
            resolve(None).unwrap().canonicalize().unwrap(),
            share.canonicalize().unwrap()
        );
        make(&exe.join("presets"));
        assert_eq!(resolve(None), Some(exe.clone()));
        assert_eq!(resolve(Some("/elsewhere")), Some(PathBuf::from("/elsewhere")));
        assert_eq!(resolve(Some("")), Some(exe.clone()));
    }

    #[test]
    fn user_paths() {
        let paths = UserPaths::new(Path::new("/config"), Path::new("/data"));
        assert_eq!(paths.settings, Path::new("/config/settings.json"));
        assert_eq!(paths.presets, Path::new("/data/presets"));
        assert_eq!(paths.log, Path::new("/data/foreskin.log"));
        assert_eq!(paths.templates, Path::new("/data/templates"));
    }

    #[test]
    fn user_presets_win_and_need_icons() {
        let root = tempfile::tempdir().unwrap();
        let bundled = make(&root.path().join("bundled"));
        let user = make(&root.path().join("user"));
        for file in ["B 2.0.pjson", "B 2.0.dat", "A.pjson", "A.dat", "NoIcons.pjson"] {
            fs::write(bundled.join(file), "").unwrap();
        }
        for file in ["A.pjson.zst", "A.dat"] {
            fs::write(user.join(file), "").unwrap();
        }
        assert_eq!(
            list_presets(&bundled, &user),
            [Preset::new("A", &user), Preset::new("B 2.0", &bundled)]
        );
    }
}
