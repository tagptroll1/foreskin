//! How this copy of Foreskin was installed, and so which release file replaces it.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::release::{Asset, Release};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Linux,
    Windows,
    /// No release is built for it.
    Other,
}

impl Os {
    pub const CURRENT: Os = if cfg!(windows) {
        Os::Windows
    } else if cfg!(target_os = "linux") {
        Os::Linux
    } else {
        Os::Other
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallKind {
    /// Read-only store path: only the package manager can update it.
    Nix,
    /// A build from the repository: assets come from the checkout or `FORESKIN_ASSETS`.
    Dev,
    /// Inno Setup: run the new setup.
    WindowsInstaller,
    /// Unpacked zip: replace the folder's contents.
    WindowsFolder,
    /// Unpacked tarball, or `install.sh`: swap the folder.
    LinuxFolder,
}

/// What the exe's folder looks like; the only file system questions detection asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Probe {
    pub has_presets: bool,
    pub has_uninstaller: bool,
}

impl Probe {
    pub fn of(dir: &Path) -> Self {
        Self {
            has_presets: dir.join("presets").is_dir(),
            has_uninstaller: dir.join("unins000.exe").is_file(),
        }
    }
}

/// Pure so that every kind is tested on Linux. `assets_env` is `FORESKIN_ASSETS`.
pub fn detect(os: Os, exe: &Path, assets_env: Option<&OsStr>, probe: Probe) -> InstallKind {
    if exe.starts_with("/nix/store/") {
        return InstallKind::Nix;
    }
    if assets_env.is_some() || !probe.has_presets {
        return InstallKind::Dev;
    }
    match os {
        Os::Windows if probe.has_uninstaller => InstallKind::WindowsInstaller,
        Os::Windows => InstallKind::WindowsFolder,
        Os::Linux => InstallKind::LinuxFolder,
        Os::Other => InstallKind::Dev,
    }
}

/// The kind of the running program and its exe path (kept: after a swap on Linux
/// `current_exe` no longer names the new file).
pub fn detect_current() -> Option<(InstallKind, PathBuf)> {
    let exe = std::env::current_exe().ok()?;
    let probe = Probe::of(exe.parent()?);
    let kind = detect(Os::CURRENT, &exe, std::env::var_os("FORESKIN_ASSETS").as_deref(), probe);
    Some((kind, exe))
}

impl InstallKind {
    pub fn can_update(self) -> bool {
        self.asset_suffix().is_some()
    }

    /// The end of the release file name for this kind.
    fn asset_suffix(self) -> Option<&'static str> {
        match self {
            Self::LinuxFolder => Some("-linux-x86_64.tar.gz"),
            Self::WindowsFolder => Some("-windows-x86_64.zip"),
            Self::WindowsInstaller => Some("-windows-x86_64-setup.exe"),
            Self::Nix | Self::Dev => None,
        }
    }

    /// Whether the install folder is replaced in place (as opposed to running a setup).
    pub fn is_folder(self) -> bool {
        matches!(self, Self::LinuxFolder | Self::WindowsFolder)
    }
}

/// The release file to download for `kind`; `None` for kinds that do not update themselves.
pub fn asset_for(kind: InstallKind, release: &Release) -> Option<&Asset> {
    let suffix = kind.asset_suffix()?;
    release
        .assets
        .iter()
        .find(|a| a.name.starts_with("foreskin-") && a.name.ends_with(suffix))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: Probe = Probe {
        has_presets: true,
        has_uninstaller: false,
    };

    fn kind(os: Os, exe: &str, env: Option<&str>, probe: Probe) -> InstallKind {
        detect(os, Path::new(exe), env.map(OsStr::new), probe)
    }

    #[test]
    fn every_kind_is_detected() {
        let installed = Probe {
            has_uninstaller: true,
            ..FULL
        };
        let bare = Probe {
            has_presets: false,
            ..FULL
        };
        let nix = "/nix/store/abc-foreskin/bin/foreskin";
        assert_eq!(kind(Os::Linux, nix, None, FULL), InstallKind::Nix);
        assert_eq!(
            kind(Os::Linux, "/repo/target/debug/foreskin", None, bare),
            InstallKind::Dev
        );
        assert_eq!(
            kind(Os::Linux, "/opt/f/foreskin", Some("/repo/assets"), FULL),
            InstallKind::Dev
        );
        assert_eq!(
            kind(Os::Windows, r"C:\f\foreskin.exe", None, installed),
            InstallKind::WindowsInstaller
        );
        assert_eq!(
            kind(Os::Windows, r"C:\f\foreskin.exe", None, FULL),
            InstallKind::WindowsFolder
        );
        assert_eq!(
            kind(Os::Linux, "/home/u/.local/lib/foreskin/foreskin", None, FULL),
            InstallKind::LinuxFolder
        );
        assert_eq!(kind(Os::Other, "/x/foreskin", None, FULL), InstallKind::Dev);
    }

    #[test]
    fn the_store_wins_over_everything() {
        assert_eq!(
            kind(Os::Linux, "/nix/store/x/foreskin", Some("a"), FULL),
            InstallKind::Nix
        );
    }

    fn release() -> Release {
        let json = r#"{"tag_name":"v0.8","html_url":"u","assets":[
            {"name":"foreskin-0.8-linux-x86_64.tar.gz","browser_download_url":"l","size":1},
            {"name":"foreskin-0.8-windows-x86_64.zip","browser_download_url":"z","size":2},
            {"name":"foreskin-0.8-windows-x86_64-setup.exe","browser_download_url":"s","size":3},
            {"name":"SHA256SUMS","browser_download_url":"c","size":4}]}"#;
        Release::parse(json).unwrap()
    }

    #[test]
    fn each_kind_gets_its_own_file() {
        let release = release();
        let url = |k| asset_for(k, &release).map(|a| a.url.as_str());
        assert_eq!(url(InstallKind::LinuxFolder), Some("l"));
        assert_eq!(url(InstallKind::WindowsFolder), Some("z"));
        assert_eq!(url(InstallKind::WindowsInstaller), Some("s"));
        assert_eq!(url(InstallKind::Nix), None);
        assert_eq!(url(InstallKind::Dev), None);
        assert!(!InstallKind::Nix.can_update() && InstallKind::LinuxFolder.can_update());
    }
}
