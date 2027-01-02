//! Putting the downloaded tree in place of the installed one, and cleaning up after it.
//! Plain `std::fs` on paths, so the Windows zip replacement is tested on Linux too.

use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use crate::error::Error;

/// Start of the name of a download kept next to the install folder.
pub const TEMP_PREFIX: &str = ".foreskin-update-";

/// `<dir>.new` or `<dir>.old`, next to `dir` (same file system, so renames work).
fn sibling(dir: &Path, suffix: &str) -> PathBuf {
    let mut name: OsString = dir.file_name().unwrap_or(OsStr::new("foreskin")).to_owned();
    name.push(suffix);
    dir.with_file_name(name)
}

/// The Windows exe that cannot be deleted while it runs: renamed to `<exe>.old`.
fn old_exe(exe: &Path) -> PathBuf {
    sibling(exe, ".old")
}

fn remove_any(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Archives hold one top-level folder; that is the new tree.
fn single_folder(dir: &Path) -> Result<PathBuf, Error> {
    let mut entries = fs::read_dir(dir)?.collect::<Result<Vec<_>, _>>()?;
    match entries.pop() {
        Some(entry) if entries.is_empty() && entry.path().is_dir() => Ok(entry.path()),
        _ => Err(Error::BadArchive("expected one top-level folder".into())),
    }
}

fn unpack_tar_gz(archive: &Path, into: &Path) -> Result<(), Error> {
    let tar = flate2::read::GzDecoder::new(File::open(archive)?);
    let mut tar = tar::Archive::new(tar);
    tar.set_preserve_permissions(true);
    // `unpack` refuses entries that would land outside `into`.
    tar.unpack(into).map_err(|e| Error::BadArchive(e.to_string()))
}

fn unpack_zip(archive: &Path, into: &Path) -> Result<(), Error> {
    // `extract` refuses entries that would land outside `into`.
    Ok(zip::ZipArchive::new(File::open(archive)?)?.extract(into)?)
}

/// Unpacks into a fresh `<install_dir>.new` and returns the new tree inside it.
fn unpack_next_to(
    archive: &Path,
    install_dir: &Path,
    unpack: fn(&Path, &Path) -> Result<(), Error>,
) -> Result<(PathBuf, PathBuf), Error> {
    let staging = sibling(install_dir, ".new");
    remove_any(&staging)?;
    fs::create_dir(&staging)?;
    let tree = unpack(archive, &staging).and_then(|()| single_folder(&staging));
    match tree {
        Ok(tree) => Ok((staging, tree)),
        Err(error) => {
            let _ = remove_any(&staging);
            Err(error)
        }
    }
}

/// Linux: the new tree takes the place of `install_dir` by two renames. The running process
/// keeps its open binary. Until the first rename nothing of the old install is touched; if the
/// second fails the first is undone.
pub fn install_tarball(archive: &Path, install_dir: &Path) -> Result<(), Error> {
    let (staging, tree) = unpack_next_to(archive, install_dir, unpack_tar_gz)?;
    let old = sibling(install_dir, ".old");
    remove_any(&old)?;
    fs::rename(install_dir, &old)?;
    if let Err(error) = fs::rename(&tree, install_dir) {
        let _ = fs::rename(&old, install_dir);
        return Err(error.into());
    }
    // The update is installed; leftovers are for the next start if these fail.
    let _ = remove_any(&old);
    let _ = remove_any(&staging);
    Ok(())
}

/// Windows zip: the folder of a running exe cannot be renamed, so its contents are replaced.
/// The old contents wait in `<install_dir>.old` and are put back if the replacement fails.
pub fn install_zip(archive: &Path, install_dir: &Path, exe: &Path) -> Result<(), Error> {
    let (staging, tree) = unpack_next_to(archive, install_dir, unpack_zip)?;
    let backup = sibling(install_dir, ".old");
    let replaced = replace_contents(install_dir, &tree, &backup, exe);
    let _ = remove_any(&staging);
    match replaced {
        // The update is installed; leftovers are for the next start if this fails.
        Ok(()) => {
            let _ = remove_any(&backup);
            Ok(())
        }
        // Only if empty: it may hold files that could not be restored.
        Err(error) => {
            let _ = fs::remove_dir(&backup);
            Err(error.into())
        }
    }
}

/// Moves instead of deleting, so that every step can be undone.
fn replace_contents(install_dir: &Path, tree: &Path, backup: &Path, exe: &Path) -> io::Result<()> {
    remove_any(backup)?;
    fs::create_dir(backup)?;
    // A running exe may be renamed, but has to stay in its folder.
    let old = old_exe(exe);
    remove_any(&old)?;
    fs::rename(exe, &old)?;
    let mut saved = Vec::new();
    let mut placed = Vec::new();
    let moved = move_entries(install_dir, backup, &old, &mut saved)
        .and_then(|()| move_entries(tree, install_dir, &old, &mut placed));
    if moved.is_err() {
        // A failing step does not stop the others: restore as much as possible.
        for name in placed {
            let _ = remove_any(&install_dir.join(name));
        }
        for name in saved {
            let _ = fs::rename(backup.join(&name), install_dir.join(&name));
        }
        let _ = fs::rename(&old, exe);
    }
    moved
}

/// Renames every entry of `from` except `keep` into `to`, noting in `moved` those that made it.
fn move_entries(from: &Path, to: &Path, keep: &Path, moved: &mut Vec<OsString>) -> io::Result<()> {
    // Listed up front: the folder must not change while it is iterated.
    let names = fs::read_dir(from)?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<io::Result<Vec<_>>>()?;
    for name in names {
        let path = from.join(&name);
        if path != keep {
            fs::rename(path, to.join(&name))?;
            moved.push(name);
        }
    }
    Ok(())
}

/// Removes what an update or an interrupted one left behind. Failures are logged by the
/// caller, one string each.
pub fn cleanup(install_dir: &Path, exe: &Path) -> Vec<String> {
    let mut failures = Vec::new();
    let mut remove = |path: PathBuf| {
        if let Err(error) = remove_any(&path) {
            failures.push(format!("{}: {error}", path.display()));
        }
    };
    remove(sibling(install_dir, ".new"));
    remove(sibling(install_dir, ".old"));
    remove(old_exe(exe));
    for dir in [install_dir.parent().map(Path::to_path_buf), Some(std::env::temp_dir())]
        .into_iter()
        .flatten()
    {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with(TEMP_PREFIX) {
                remove(entry.path());
            }
        }
    }
    failures
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const TOP: &str = "foreskin-0.8-linux-x86_64";

    /// The files of a release folder: (path inside the top folder, content).
    const FILES: [(&str, &str); 3] = [
        ("foreskin", "new binary"),
        ("presets/a.json", "new preset"),
        ("README.md", "new"),
    ];

    fn tarball(path: &Path, top: &str) {
        let gz = flate2::write::GzEncoder::new(File::create(path).unwrap(), flate2::Compression::fast());
        let mut tar = tar::Builder::new(gz);
        for (name, content) in FILES {
            let mut header = tar::Header::new_gnu();
            header.set_size(content.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            tar.append_data(&mut header, format!("{top}/{name}"), content.as_bytes())
                .unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap();
    }

    /// A release zip of `FILES` and `extra`.
    fn zipfile(path: &Path, extra: &[(&str, &str)]) {
        let mut zip = zip::ZipWriter::new(File::create(path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        for (name, content) in FILES.iter().chain(extra) {
            zip.start_file(format!("{TOP}/{name}"), options).unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    /// `<root>/foreskin` with an old install in it.
    fn old_install(root: &Path) -> PathBuf {
        let dir = root.join("foreskin");
        fs::create_dir_all(dir.join("presets")).unwrap();
        fs::write(dir.join("foreskin"), "old binary").unwrap();
        fs::write(dir.join("presets/old.json"), "old preset").unwrap();
        dir
    }

    fn read(path: PathBuf) -> String {
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn tarball_swaps_the_install_folder() {
        let root = tempfile::tempdir().unwrap();
        let dir = old_install(root.path());
        let archive = root.path().join("a.tar.gz");
        tarball(&archive, TOP);

        install_tarball(&archive, &dir).unwrap();

        assert_eq!(read(dir.join("foreskin")), "new binary");
        assert_eq!(read(dir.join("presets/a.json")), "new preset");
        assert!(!dir.join("presets/old.json").exists());
        assert!(!sibling(&dir, ".new").exists() && !sibling(&dir, ".old").exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(dir.join("foreskin")).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0o111, "the binary stays executable");
        }
    }

    #[test]
    fn a_bad_tarball_leaves_the_old_install_untouched() {
        let root = tempfile::tempdir().unwrap();
        let dir = old_install(root.path());
        let archive = root.path().join("a.tar.gz");
        fs::write(&archive, "not a tarball").unwrap();

        assert!(install_tarball(&archive, &dir).is_err());

        assert_eq!(read(dir.join("foreskin")), "old binary");
        assert!(!sibling(&dir, ".new").exists() && !sibling(&dir, ".old").exists());
    }

    #[test]
    fn a_tarball_with_two_top_folders_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let dir = old_install(root.path());
        let archive = root.path().join("a.tar.gz");
        let gz = flate2::write::GzEncoder::new(File::create(&archive).unwrap(), flate2::Compression::fast());
        let mut tar = tar::Builder::new(gz);
        for name in ["a/x", "b/y"] {
            let mut header = tar::Header::new_gnu();
            header.set_size(1);
            header.set_cksum();
            tar.append_data(&mut header, name, "z".as_bytes()).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap();
        assert!(matches!(install_tarball(&archive, &dir), Err(Error::BadArchive(_))));
        assert_eq!(read(dir.join("foreskin")), "old binary");
    }

    #[test]
    fn zip_replaces_the_contents_and_keeps_the_old_exe() {
        let root = tempfile::tempdir().unwrap();
        let dir = old_install(root.path());
        let exe = dir.join("foreskin");
        let archive = root.path().join("a.zip");
        zipfile(&archive, &[]);

        install_zip(&archive, &dir, &exe).unwrap();

        assert_eq!(read(exe.clone()), "new binary");
        assert_eq!(read(dir.join("foreskin.old")), "old binary");
        assert_eq!(read(dir.join("presets/a.json")), "new preset");
        assert!(!dir.join("presets/old.json").exists());
        assert!(!sibling(&dir, ".new").exists());
    }

    #[test]
    fn a_zip_update_that_fails_midway_restores_the_old_install() {
        let root = tempfile::tempdir().unwrap();
        let dir = old_install(root.path());
        let exe = dir.join("foreskin");
        let archive = root.path().join("a.zip");
        // A folder cannot be renamed onto the file that the old exe now is.
        zipfile(&archive, &[("foreskin.old/x", "x")]);

        assert!(install_zip(&archive, &dir, &exe).is_err());

        assert_eq!(read(exe), "old binary");
        assert_eq!(read(dir.join("presets/old.json")), "old preset");
        for gone in [
            dir.join("README.md"),
            dir.join("presets/a.json"),
            dir.join("foreskin.old"),
            sibling(&dir, ".new"),
            sibling(&dir, ".old"),
        ] {
            assert!(!gone.exists(), "{} should be gone", gone.display());
        }
    }

    #[test]
    fn a_zip_update_replaces_a_leftover_backup() {
        let root = tempfile::tempdir().unwrap();
        let dir = old_install(root.path());
        let exe = dir.join("foreskin");
        let leftover = sibling(&dir, ".old");
        fs::create_dir_all(leftover.join("presets")).unwrap();
        fs::write(leftover.join("presets/older.json"), "x").unwrap();
        let archive = root.path().join("a.zip");
        zipfile(&archive, &[]);

        install_zip(&archive, &dir, &exe).unwrap();

        assert_eq!(read(exe), "new binary");
        assert!(!leftover.exists());
    }

    #[test]
    fn a_bad_zip_changes_nothing() {
        let root = tempfile::tempdir().unwrap();
        let dir = old_install(root.path());
        let exe = dir.join("foreskin");
        let archive = root.path().join("a.zip");
        fs::write(&archive, "not a zip").unwrap();

        assert!(install_zip(&archive, &dir, &exe).is_err());

        assert_eq!(read(exe), "old binary");
        assert!(!dir.join("foreskin.old").exists());
    }

    #[test]
    fn cleanup_removes_leftovers_and_nothing_else() {
        let root = tempfile::tempdir().unwrap();
        let dir = old_install(root.path());
        let exe = dir.join("foreskin");
        fs::create_dir_all(sibling(&dir, ".new").join("x")).unwrap();
        fs::create_dir_all(sibling(&dir, ".old")).unwrap();
        fs::write(old_exe(&exe), "x").unwrap();
        let temp = root.path().join(format!("{TEMP_PREFIX}foreskin.zip"));
        fs::write(&temp, "x").unwrap();
        let unrelated = root.path().join("notes.txt");
        fs::write(&unrelated, "x").unwrap();

        assert!(cleanup(&dir, &exe).is_empty());

        for gone in [sibling(&dir, ".new"), sibling(&dir, ".old"), old_exe(&exe), temp] {
            assert!(!gone.exists(), "{} should be gone", gone.display());
        }
        assert!(unrelated.exists() && exe.exists());
        assert!(cleanup(&dir, &exe).is_empty(), "nothing to clean is not a failure");
    }
}
