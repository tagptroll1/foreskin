//! Downloading a release file, checking it and installing it: the steps behind "Update now".

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::error::Error;
use crate::kind::{InstallKind, asset_for};
use crate::release::{Asset, Release};
use crate::swap::{self, TEMP_PREFIX};
use crate::{checksum, http};

const CHECKSUMS_ASSET: &str = "SHA256SUMS";

/// Inno Setup flags: no windows, no questions, no reboot, close the running Foreskin.
pub const INSTALLER_ARGS: [&str; 4] = ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS"];

/// One update of this installation to one release.
#[derive(Debug, Clone)]
pub struct Plan {
    pub kind: InstallKind,
    pub asset: Asset,
    sums_url: String,
    install_dir: PathBuf,
    exe: PathBuf,
    download_path: PathBuf,
}

/// Fails when a file cannot be created in `dir`: better to know before downloading.
fn ensure_writable(dir: &Path) -> Result<(), Error> {
    let probe = dir.join(format!("{TEMP_PREFIX}write-test-{}", std::process::id()));
    File::create(&probe).map_err(|_| Error::NotWritable(dir.to_path_buf()))?;
    let _ = fs::remove_file(probe);
    Ok(())
}

impl Plan {
    /// Everything that can be known before the download: the files exist in the release and
    /// the install folder can be changed. `exe` is the running program's path.
    pub fn new(kind: InstallKind, release: &Release, exe: &Path) -> Result<Self, Error> {
        if !kind.can_update() {
            return Err(Error::Unsupported);
        }
        let asset = asset_for(kind, release).ok_or_else(|| Error::NoAsset(release.tag.clone()))?;
        let sums = release
            .assets
            .iter()
            .find(|a| a.name == CHECKSUMS_ASSET)
            .ok_or(Error::NoChecksums)?;
        let install_dir = exe.parent().ok_or(Error::Unsupported)?.to_path_buf();
        // The download goes next to the install folder, so that a rename moves it nowhere else
        // than within one file system. The installer needs no such care.
        let download_dir = if kind.is_folder() {
            let parent = install_dir.parent().ok_or(Error::Unsupported)?.to_path_buf();
            ensure_writable(&install_dir)?;
            ensure_writable(&parent)?;
            parent
        } else {
            std::env::temp_dir()
        };
        Ok(Self {
            kind,
            download_path: download_dir.join(format!("{TEMP_PREFIX}{}", asset.name)),
            asset: asset.clone(),
            sums_url: sums.url.clone(),
            install_dir,
            exe: exe.to_path_buf(),
        })
    }

    /// Downloads the file and checks it against `SHA256SUMS`; `progress` gets (done, total)
    /// bytes. Set `cancel` to stop. On any error the download is gone.
    pub fn download(&self, cancel: &AtomicBool, progress: &mut dyn FnMut(u64, u64)) -> Result<(), Error> {
        let result = self.download_and_verify(cancel, progress);
        if result.is_err() {
            let _ = fs::remove_file(&self.download_path);
        }
        result
    }

    fn download_and_verify(&self, cancel: &AtomicBool, progress: &mut dyn FnMut(u64, u64)) -> Result<(), Error> {
        // The small file first: no point in downloading what cannot be checked.
        let sums = http::get_text(&self.sums_url, "*/*")?;
        if checksum::expected_for(&sums, &self.asset.name).is_none() {
            return Err(Error::ChecksumMissing(self.asset.name.clone()));
        }
        http::get_stream(&self.asset.url, |reader| {
            let mut file = File::create(&self.download_path)?;
            copy_with_progress(reader, &mut file, self.asset.size, cancel, progress)
        })?;
        checksum::verify_file(&sums, &self.asset.name, &self.download_path)
    }

    /// Folder kinds: replaces the installed files with the verified download, then deletes it.
    pub fn install(&self) -> Result<(), Error> {
        let result = match self.kind {
            InstallKind::LinuxFolder => swap::install_tarball(&self.download_path, &self.install_dir),
            InstallKind::WindowsFolder => swap::install_zip(&self.download_path, &self.install_dir, &self.exe),
            _ => Err(Error::Unsupported),
        };
        let _ = fs::remove_file(&self.download_path);
        result
    }

    /// Installer kind: starts the verified setup, which closes and restarts the app itself.
    pub fn launch_installer(&self) -> Result<(), Error> {
        if self.kind != InstallKind::WindowsInstaller {
            return Err(Error::Unsupported);
        }
        let mut setup = Command::new(&self.download_path);
        setup.args(INSTALLER_ARGS);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP: the setup outlives this process.
            setup.creation_flags(0x0000_0008 | 0x0000_0200);
        }
        setup.spawn()?;
        Ok(())
    }

    /// Folder kinds: starts the (new) program at the path of the running one with the same
    /// arguments. The path is the one from before the install: after a swap on Linux the
    /// running process no longer knows it.
    pub fn restart(&self) -> Result<(), Error> {
        Command::new(&self.exe).args(std::env::args_os().skip(1)).spawn()?;
        Ok(())
    }

    /// Deletes a download that will not be used (a cancelled or declined update).
    pub fn discard(&self) {
        let _ = fs::remove_file(&self.download_path);
    }
}

/// Removes what an update left behind, for the running program at `exe`. Each failure is a
/// line for the log.
pub fn clean_leftovers(kind: InstallKind, exe: &Path) -> Vec<String> {
    match (kind.can_update(), exe.parent()) {
        (true, Some(install_dir)) => swap::cleanup(install_dir, exe),
        _ => Vec::new(),
    }
}

fn copy_with_progress(
    reader: &mut dyn Read,
    writer: &mut impl Write,
    total: u64,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u64, u64),
) -> Result<(), Error> {
    let mut buffer = vec![0u8; 64 * 1024];
    let mut done = 0u64;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let n = reader.read(&mut buffer)?;
        if n == 0 {
            return Ok(writer.flush()?);
        }
        writer.write_all(&buffer[..n])?;
        done += n as u64;
        progress(done, total);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(with_sums: bool) -> Release {
        let sums = r#",{"name":"SHA256SUMS","browser_download_url":"c","size":4}"#;
        let json = format!(
            r#"{{"tag_name":"v0.8","html_url":"u","assets":[
            {{"name":"foreskin-0.8-linux-x86_64.tar.gz","browser_download_url":"l","size":1}}{}]}}"#,
            if with_sums { sums } else { "" }
        );
        Release::parse(&json).unwrap()
    }

    fn exe(root: &Path) -> PathBuf {
        let dir = root.join("foreskin");
        fs::create_dir_all(&dir).unwrap();
        dir.join("foreskin")
    }

    #[test]
    fn a_plan_needs_the_asset_the_checksums_and_a_writable_folder() {
        let root = tempfile::tempdir().unwrap();
        let exe = exe(root.path());
        let plan = Plan::new(InstallKind::LinuxFolder, &release(true), &exe).unwrap();
        assert_eq!(plan.asset.name, "foreskin-0.8-linux-x86_64.tar.gz");
        assert_eq!(plan.download_path.parent(), Some(root.path()));

        let no_sums = Plan::new(InstallKind::LinuxFolder, &release(false), &exe);
        assert!(matches!(no_sums, Err(Error::NoChecksums)));
        let nix = Plan::new(InstallKind::Nix, &release(true), &exe);
        assert!(matches!(nix, Err(Error::Unsupported)));
        let zip = Plan::new(InstallKind::WindowsFolder, &release(true), &exe);
        assert!(matches!(zip, Err(Error::NoAsset(_))));

        let missing = root.path().join("gone/foreskin");
        let unwritable = Plan::new(InstallKind::LinuxFolder, &release(true), &missing);
        assert!(matches!(unwritable, Err(Error::NotWritable(_))));
    }

    #[test]
    fn progress_counts_bytes_and_cancel_stops() {
        let data = vec![7u8; 200_000];
        let mut out = Vec::new();
        let mut seen = Vec::new();
        let cancel = AtomicBool::new(false);
        copy_with_progress(&mut data.as_slice(), &mut out, 200_000, &cancel, &mut |d, t| {
            seen.push((d, t))
        })
        .unwrap();
        assert_eq!(out, data);
        assert_eq!(seen.last(), Some(&(200_000, 200_000)));

        cancel.store(true, Ordering::Relaxed);
        let stopped = copy_with_progress(&mut data.as_slice(), &mut Vec::new(), 1, &cancel, &mut |_, _| {});
        assert!(matches!(stopped, Err(Error::Cancelled)));
    }

    #[test]
    fn the_installer_flags_are_the_silent_ones() {
        assert_eq!(
            INSTALLER_ARGS,
            ["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS"]
        );
    }

    #[test]
    fn leftovers_are_only_cleaned_for_installs_that_update() {
        let root = tempfile::tempdir().unwrap();
        let exe = exe(root.path());
        let stale = root.path().join("foreskin.new");
        fs::create_dir(&stale).unwrap();
        assert!(clean_leftovers(InstallKind::Dev, &exe).is_empty());
        assert!(stale.exists());
        assert!(clean_leftovers(InstallKind::LinuxFolder, &exe).is_empty());
        assert!(!stale.exists());
    }
}
