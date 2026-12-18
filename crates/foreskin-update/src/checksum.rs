//! `SHA256SUMS` (the `sha256sum` format, `<hex>  <name>`) and checking a download against it.

use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::error::Error;

/// The hex digest listed for `name`, lowercase.
pub fn expected_for(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hash, file) = line.split_once(char::is_whitespace)?;
        // `sha256sum` marks binary mode with a `*` before the name.
        let file = file.trim().trim_start_matches('*');
        (file == name).then(|| hash.to_ascii_lowercase())
    })
}

pub fn sha256_hex(mut reader: impl Read) -> std::io::Result<String> {
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    let mut hex = String::with_capacity(64);
    for byte in hasher.finalize().iter() {
        let _ = write!(hex, "{byte:02x}");
    }
    Ok(hex)
}

/// Checks the file at `path` against its line in `sums`. Anything but a match is an error and
/// the file is deleted: a download that cannot be trusted must not stay around.
pub fn verify_file(sums: &str, name: &str, path: &Path) -> Result<(), Error> {
    let result = check(sums, name, path);
    if result.is_err() {
        // Already failing; a file that cannot be deleted is left to the startup cleanup.
        let _ = fs::remove_file(path);
    }
    result
}

fn check(sums: &str, name: &str, path: &Path) -> Result<(), Error> {
    let expected = expected_for(sums, name).ok_or_else(|| Error::ChecksumMissing(name.to_owned()))?;
    let actual = sha256_hex(File::open(path)?)?;
    if actual == expected {
        Ok(())
    } else {
        Err(Error::ChecksumMismatch(name.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // sha256("abc")
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    fn file(dir: &Path) -> std::path::PathBuf {
        let path = dir.join("download");
        fs::write(&path, "abc").unwrap();
        path
    }

    #[test]
    fn hashes_known_input() {
        assert_eq!(sha256_hex("abc".as_bytes()).unwrap(), ABC);
    }

    #[test]
    fn parses_sha256sum_lines() {
        let sums = format!("{ABC}  a.zip\n{}  *b.zip\n\n", ABC.to_uppercase());
        assert_eq!(expected_for(&sums, "a.zip").as_deref(), Some(ABC));
        assert_eq!(expected_for(&sums, "b.zip").as_deref(), Some(ABC));
        assert_eq!(expected_for(&sums, "c.zip"), None);
        assert_eq!(expected_for("garbage", "garbage"), None);
    }

    #[test]
    fn a_matching_download_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = file(dir.path());
        verify_file(&format!("{ABC}  d\n"), "d", &path).unwrap();
        assert!(path.exists());
    }

    #[test]
    fn mismatch_and_missing_line_delete_the_download() {
        let dir = tempfile::tempdir().unwrap();
        let path = file(dir.path());
        let wrong = format!("{}  d\n", "0".repeat(64));
        assert!(matches!(
            verify_file(&wrong, "d", &path),
            Err(Error::ChecksumMismatch(_))
        ));
        assert!(!path.exists());

        let path = file(dir.path());
        let other = format!("{ABC}  other\n");
        assert!(matches!(
            verify_file(&other, "d", &path),
            Err(Error::ChecksumMissing(_))
        ));
        assert!(!path.exists());
    }
}
