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
/// The running exe is renamed (allowed) to `<exe>.old` first; nothing is changed if that fails.
pub fn install_zip(archive: &Path, install_dir: &Path, exe: &Path) -> Result<(), Error> {
    let (staging, tree) = unpack_next_to(archive, install_dir, unpack_zip)?;
    let old = old_exe(exe);
    remove_any(&old)?;
    fs::rename(exe, &old)?;
    let replaced = replace_contents(install_dir, &tree, &old);
    let _ = remove_any(&staging);
    replaced.map_err(|error| {
        // Put the program back; the rest of the folder is whatever the replacement reached.
        let _ = fs::rename(&old, exe);
        error.into()
    })
}

fn replace_contents(install_dir: &Path, tree: &Path, keep: &Path) -> io::Result<()> {
    for entry in fs::read_dir(install_dir)? {
        let path = entry?.path();
        if path != keep {
            remove_any(&path)?;
        }
    }
    for entry in fs::read_dir(tree)? {
        let entry = entry?;
        fs::rename(entry.path(), install_dir.join(entry.file_name()))?;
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

    fn zipfile(path: &Path) {
        let mut zip = zip::ZipWriter::new(File::create(path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        for (name, content) in FILES {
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
        zipfile(&archive);

        install_zip(&archive, &dir, &exe).unwrap();

        assert_eq!(read(exe.clone()), "new binary");
        assert_eq!(read(dir.join("foreskin.old")), "old binary");
        assert_eq!(read(dir.join("presets/a.json")), "new preset");
        assert!(!dir.join("presets/old.json").exists());
        assert!(!sibling(&dir, ".new").exists());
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
