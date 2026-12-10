//! Where Factorio is installed and where it keeps its mods (`FactorioPathsProcessor.cs`,
//! `FactorioInstallValidator.cs`).

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::ImportError;
use crate::load::json;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Linux,
    Windows,
}

impl Platform {
    pub fn current() -> Self {
        if cfg!(windows) { Self::Windows } else { Self::Linux }
    }

    pub fn executable_name(self) -> &'static str {
        match self {
            Self::Linux => "factorio",
            Self::Windows => "factorio.exe",
        }
    }
}

/// The system directories the search starts from. Tests point them at a fake tree.
#[derive(Debug, Clone)]
pub struct SystemPaths {
    pub platform: Platform,
    /// Linux: the home directory.
    pub home: Option<PathBuf>,
    /// Windows: `%APPDATA%`.
    pub app_data: Option<PathBuf>,
    /// Windows: `c:\Program Files`.
    pub program_files: Option<PathBuf>,
    /// Steam installations (each with a `steamapps` directory).
    pub steam_roots: Vec<PathBuf>,
    /// Linux: directories whose subdirectories are drives (`/mnt`, `/media`, ...). Each drive
    /// is searched for a Steam library at its root or in `SteamLibrary`, for libraries Steam
    /// does not list (another OS's, or a removed one).
    pub mount_roots: Vec<PathBuf>,
}

const REGISTRY_KEYS: [&str; 2] = [r"HKLM\SOFTWARE\Valve\Steam", r"HKCU\SOFTWARE\Valve\Steam"];

impl SystemPaths {
    pub fn from_env() -> Self {
        let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        match Platform::current() {
            Platform::Windows => {
                let steam = REGISTRY_KEYS.iter().find_map(|key| registry_steam_path(key));
                Self::windows(var("APPDATA"), Some(PathBuf::from(r"c:\Program Files")), steam)
            }
            Platform::Linux => {
                let mut mount_roots = vec![PathBuf::from("/mnt"), PathBuf::from("/media")];
                if let Some(user) = var("USER") {
                    mount_roots.push(Path::new("/media").join(&user));
                    mount_roots.push(Path::new("/run/media").join(&user));
                }
                Self {
                    mount_roots,
                    ..Self::linux(var("HOME"))
                }
            }
        }
    }

    pub fn linux(home: Option<PathBuf>) -> Self {
        let steam_roots = home
            .iter()
            .flat_map(|h| [h.join(".steam/steam"), h.join(".local/share/Steam")]);
        Self {
            platform: Platform::Linux,
            steam_roots: steam_roots.collect(),
            mount_roots: Vec::new(),
            home,
            app_data: None,
            program_files: None,
        }
    }

    pub fn windows(app_data: Option<PathBuf>, program_files: Option<PathBuf>, steam: Option<PathBuf>) -> Self {
        Self {
            platform: Platform::Windows,
            home: None,
            app_data,
            program_files,
            steam_roots: steam.into_iter().collect(),
            mount_roots: Vec::new(),
        }
    }

    /// Factorio's `__PATH__system-write-data__`.
    pub fn system_write_data(&self) -> Option<PathBuf> {
        match self.platform {
            Platform::Linux => self.home.as_ref().map(|h| h.join(".factorio")),
            Platform::Windows => self.app_data.as_ref().map(|a| a.join("Factorio")),
        }
    }

    /// `~/.factorio/mods` or `%APPDATA%/Factorio/mods`.
    pub fn default_mods_dir(&self) -> Option<PathBuf> {
        self.system_write_data().map(|d| d.join("mods"))
    }

    pub fn executable_path(&self, install: &Path) -> PathBuf {
        executable_path(self.platform, install)
    }

    /// The installs to offer, the first one preselected.
    pub fn install_locations(&self) -> Vec<PathBuf> {
        let mut found = Vec::new();
        if let Some(program_files) = &self.program_files {
            let dir = program_files.join("Factorio");
            if self.is_install(&dir) {
                found.push(dir);
            }
        }
        for root in &self.steam_roots {
            let mut libraries = steam_libraries(root);
            // Linux: the Steam directory is a library even without a readable library list.
            if self.platform == Platform::Linux {
                libraries.insert(0, root.clone());
            }
            found.extend(libraries.iter().filter_map(|l| self.steam_install(l)));
        }
        if self.platform == Platform::Linux {
            let standalone = self.system_write_data().filter(|dir| self.is_install(dir));
            found.extend(standalone);
            for drive in self.mount_roots.iter().flat_map(|root| subdirectories(root)) {
                let libraries = [drive.join("SteamLibrary"), drive];
                found.extend(libraries.iter().filter_map(|l| self.steam_install(l)));
            }
            // `~/.steam/steam` is usually a link to `~/.local/share/Steam`.
            let mut seen = HashSet::new();
            found.retain(|dir| seen.insert(fs::canonicalize(dir).unwrap_or_else(|_| dir.clone())));
        }
        found
    }

    /// `<library>/steamapps/common/Factorio`. Case-insensitive: Steam created `Steamapps` or a
    /// lower-case `factorio` on some Linux setups.
    fn steam_install(&self, library: &Path) -> Option<PathBuf> {
        ["steamapps", "Steamapps"]
            .iter()
            .flat_map(|apps| subdirectories(&library.join(apps).join("common")))
            .find(|dir| dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("factorio")) && self.is_install(dir))
    }

    fn is_install(&self, dir: &Path) -> bool {
        dir.join("config-path.cfg").is_file()
            || (self.platform == Platform::Linux && self.executable_path(dir).is_file())
    }
}

/// `SteamPath` from the registry, read with `reg.exe`.
fn registry_steam_path(key: &str) -> Option<PathBuf> {
    let mut command = Command::new("reg");
    command.args(["query", key, "/v", "SteamPath"]);
    super::runner::hide_window(&mut command);
    let output = command.output().ok().filter(|o| o.status.success())?;
    parse_registry_value(&String::from_utf8_lossy(&output.stdout), "SteamPath").map(PathBuf::from)
}

/// The data of a string value in `reg query` output.
pub fn parse_registry_value(output: &str, name: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let rest = line.trim_start().strip_prefix(name)?;
        let data = rest.trim_start().strip_prefix("REG_SZ")?.trim();
        (!data.is_empty()).then(|| data.to_string())
    })
}

/// Subdirectories of `dir`, sorted; none if it cannot be read.
fn subdirectories(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    dirs
}

/// Library list locations: current Steam keeps it in `config`, older ones in `steamapps`
/// (`Steamapps` on some Linux installs).
const LIBRARY_LISTS: [&str; 3] = [
    "config/libraryfolders.vdf",
    "steamapps/libraryfolders.vdf",
    "Steamapps/libraryfolders.vdf",
];

/// The `"path"` entries of Steam's `libraryfolders.vdf` files, without repeats.
pub fn steam_libraries(steam_root: &Path) -> Vec<PathBuf> {
    let mut libraries = Vec::new();
    for list in LIBRARY_LISTS {
        for library in library_list(&steam_root.join(list)) {
            if !libraries.contains(&library) {
                libraries.push(library);
            }
        }
    }
    libraries
}

fn library_list(file: &Path) -> Vec<PathBuf> {
    let Ok(text) = fs::read_to_string(file) else {
        return Vec::new();
    };
    let value = |line: &str| {
        if !line.contains("\"path\"") {
            return None;
        }
        let head = &line[..line.rfind('"')?];
        let path = &head[head.rfind('"')? + 1..];
        (!path.is_empty()).then(|| PathBuf::from(path.replace(r"\\", r"\")))
    };
    text.lines().filter_map(value).collect()
}

pub fn executable_path(platform: Platform, install: &Path) -> PathBuf {
    install.join("bin").join("x64").join(platform.executable_name())
}

pub const NOT_AN_INSTALL_MESSAGE: &str = "Selected directory doesnt seem to be a factorio install folder (it should \
at the very least have \"bin\" and \"data\" folders, along with a \"config-path.cfg\" file)";

pub const NOT_A_MODS_FOLDER_MESSAGE: &str = "Selected directory doesnt seem to be a factorio mods folder (it should \
at the very least have \"mod-list.json\" file)";

/// The install root of a browsed folder: the root itself, its `bin` or its `bin/x64`.
pub fn normalize_install_path(platform: Platform, selected: &Path) -> Option<PathBuf> {
    let exe = platform.executable_name();
    if executable_path(platform, selected).is_file() {
        return Some(selected.to_path_buf());
    }
    let parent = |path: &Path| path.parent().map_or_else(|| path.to_path_buf(), Path::to_path_buf);
    if selected.join("x64").join(exe).is_file() {
        return Some(parent(selected));
    }
    if selected.join(exe).is_file() {
        return Some(parent(&parent(selected)));
    }
    None
}

/// The install root the OK button uses for the typed location.
pub fn resolve_install_path(platform: Platform, typed: &Path) -> Result<PathBuf, ImportError> {
    if !typed.is_dir() {
        return Err(ImportError::InstallDirMissing);
    }
    let mut install = typed.to_path_buf();
    if !executable_path(platform, &install).is_file() && install.join(platform.executable_name()).is_file() {
        // C#: `GetDirectoryName` of the typed text, then two levels up. Without a trailing
        // separator that ends one level too high.
        let text = typed.to_string_lossy();
        let directory = if text.ends_with(['/', '\\']) {
            Some(typed)
        } else {
            typed.parent()
        };
        let root = directory.and_then(Path::parent).and_then(Path::parent);
        install = root.map(Path::to_path_buf).unwrap_or_default();
    }
    if executable_path(platform, &install).is_file() {
        Ok(install)
    } else {
        Err(ImportError::ExecutableMissing)
    }
}

/// A Factorio version that Foreman supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FactorioVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl FactorioVersion {
    /// Missing or unreadable parts are 0, as in `FileVersionInfo`.
    pub fn parse(text: &str) -> Self {
        let mut parts = text.split('.').map(|p| p.trim().parse::<u32>().unwrap_or(0));
        let mut next = || parts.next().unwrap_or(0);
        Self {
            major: next(),
            minor: next(),
            patch: next(),
        }
    }

    /// `foremanexport_2.0.0` and the like.
    pub fn bundled_mod_name(self, stem: &str) -> String {
        format!("{stem}_{}.0.0", self.major)
    }
}

/// The version text in `data/base/info.json`; empty if there is none. (C# reads the version
/// resource of `factorio.exe`, which Linux binaries do not have.)
fn base_version(install: &Path) -> String {
    let text = fs::read_to_string(install.join("data/base/info.json")).unwrap_or_default();
    let info: Option<serde_json::Value> = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok();
    info.and_then(|v| json::string(&v, "version")).unwrap_or_default()
}

/// Requires a 2.x Factorio, 2.0.7 or newer.
pub fn validate_install(platform: Platform, install: &Path) -> Result<FactorioVersion, ImportError> {
    let fail = |message: String| Err(ImportError::UnsupportedVersion(message));
    if !executable_path(platform, install).is_file() {
        return fail("Could not find factorio.exe. Please select a valid Factorio install location.".into());
    }
    let text = base_version(install);
    let version = FactorioVersion::parse(&text);
    if version.major < 2 {
        log::error!(
            "Factorio version 0.x or 1.x instead of 2.x - use Foreman dev.13 or below for these factorio installs. ({text})"
        );
        return fail(
            "Factorio Version below 2.0 can not be used with this version of Foreskin. Please use Factorio 2.0 or \
             newer. Alternatively download dev.13 or under of foreman 2.0 for pre factorio 2.0."
                .into(),
        );
    }
    if version.major > 2 {
        log::error!("Factorio version 3.x+ isnt supported. ({text})");
        return fail(
            "Factorio Version 3.x+ can not be used with this version of Foreskin. Sit tight and wait for \
             update...\nYou can also try to msg me on discord (u\\DanielKotes) if for some reason I am not already \
             aware of this."
                .into(),
        );
    }
    if version.minor == 0 && version.patch < 7 {
        log::error!("Factorio version was too old. {text} instead of 2.0.7+");
        return fail(format!(
            "Factorio version ({text}) can not be used with Foreskin. Please use Factorio 2.0.7 or newer."
        ));
    }
    Ok(version)
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UserPathError {
    #[error(
        "config-path.cfg missing from the install location. Maybe run Factorio once to ensure all files are there?\nAlternatively a reinstall might be required."
    )]
    NoConfigPath,
    #[error("config.ini could not be found. Factorio setup is corrupted?")]
    NoConfigIni,
}

/// The user data directory of an install: `config-path.cfg` names the directory of
/// `config.ini`, whose `write-data` names it.
pub fn user_data_path(system: &SystemPaths, install: &Path) -> Result<PathBuf, UserPathError> {
    let config_path = install.join("config-path.cfg");
    let Ok(config) = fs::read_to_string(&config_path) else {
        log::error!(
            "config-path.cfg was not found at {}. this was supposed to be the install folder",
            install.display()
        );
        return Err(UserPathError::NoConfigPath);
    };
    let first = config.trim_start_matches('\u{feff}').lines().next().unwrap_or_default();
    // Skips "config-path=".
    let value = first.get(12..).unwrap_or_default();
    let config_ini = process_path_string(system, value, install).join("config.ini");

    let Ok(ini) = fs::read_to_string(&config_ini) else {
        log::error!(
            "config.ini file was not found at {}. config-path.cfg was at {} and linked here.",
            config_ini.display(),
            config_path.display()
        );
        return Err(UserPathError::NoConfigIni);
    };
    let write_data = |line: &str| {
        let at = line.find("write-data").filter(|_| !line.starts_with(';'))?;
        Some(line.get(at + 11..).unwrap_or_default().to_string())
    };
    let value = ini.lines().filter_map(write_data).next_back().unwrap_or_default();
    Ok(process_path_string(system, &value, install))
}

/// Expands a path of Factorio's config files. Anything unknown is the install directory.
pub fn process_path_string(system: &SystemPaths, input: &str, install: &Path) -> PathBuf {
    let (base, rest) = if let Some(rest) = input.strip_prefix(".factorio") {
        (Some(install.to_path_buf()), rest)
    } else if let Some(rest) = input.strip_prefix("__PATH__executable__") {
        (Some(install.join("bin").join("x64")), rest)
    } else if let Some(rest) = input.strip_prefix("__PATH__system-write-data__") {
        (system.system_write_data(), rest)
    } else {
        (None, "")
    };
    let Some(mut path) = base else {
        log::error!(
            "path string (from one of the config files) did not start as expected (.factorio || __PATH__executable__ \
             || __PATH__system-write-data__). Path string:{input}"
        );
        return install.to_path_buf();
    };
    // Drop the separator, then climb once per "..", discarding what preceded it.
    let rest = rest.replace('\\', "/");
    let mut folder = skip_first(&rest);
    while let Some(at) = folder.find("..") {
        if let Some(parent) = path.parent() {
            path = parent.to_path_buf();
        }
        folder = skip_first(&folder[at + 2..]);
    }
    path.extend(folder.split('/').filter(|part| !part.is_empty()));
    path
}

fn skip_first(text: &str) -> &str {
    let mut chars = text.chars();
    chars.next();
    chars.as_str()
}

fn has_mod_list(mods: &Path) -> bool {
    mods.join("mod-list.json").is_file()
}

/// True if a browsed folder looks like a mods folder.
pub fn is_mods_dir(dir: &Path) -> bool {
    has_mod_list(dir)
}

/// The mods folder: the manual choice if it has a `mod-list.json`, else the one the install's
/// config names, else (config unreadable) the platform default if it has a mod list.
pub fn mods_dir(system: &SystemPaths, install: &Path, manual: Option<&Path>) -> Result<PathBuf, ImportError> {
    if let Some(dir) = manual.filter(|d| !d.as_os_str().is_empty() && has_mod_list(d)) {
        return Ok(dir.to_path_buf());
    }
    match user_data_path(system, install) {
        Ok(user) => Ok(user.join("mods")),
        Err(error) => {
            log::error!("{error}");
            let default = system.default_mods_dir().filter(|d| has_mod_list(d));
            default.ok_or(ImportError::ModsFolderNotFound)
        }
    }
}
