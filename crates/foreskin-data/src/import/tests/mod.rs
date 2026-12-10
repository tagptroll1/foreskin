//! Fake installs, mods and Factorio runs. Nothing here runs a real Factorio.

mod icons;
mod paths;
mod preset;
mod runner;
mod savefile;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use image::{Rgba, RgbaImage};

/// A directory removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let unique = NEXT.fetch_add(1, Ordering::SeqCst);
        let name = format!("foreskin-import-{tag}-{}-{unique}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn join(&self, relative: &str) -> PathBuf {
        self.0.join(relative)
    }

    fn write(&self, relative: &str, content: impl AsRef<[u8]>) -> PathBuf {
        let path = self.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, content).unwrap();
        path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// `factorio_version` of a copied mod's `info.json`.
fn factorio_version_of(mod_dir: &Path) -> String {
    let text = fs::read_to_string(mod_dir.join("info.json")).unwrap();
    let info: serde_json::Value = serde_json::from_str(&text).unwrap();
    info["factorio_version"].as_str().unwrap().to_string()
}

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

/// A standalone Linux install under `<dir>/<relative>` whose user data is the install itself.
fn fake_install(dir: &TempDir, relative: &str, version: &str) -> PathBuf {
    dir.write(&format!("{relative}/bin/x64/factorio"), "");
    dir.write(
        &format!("{relative}/config-path.cfg"),
        "config-path=__PATH__executable__/../../config\nuse-system-read-write-data-directories=false\n",
    );
    dir.write(
        &format!("{relative}/config/config.ini"),
        "[path]\n; write-data=__PATH__system-write-data__\nread-data=__PATH__executable__/../../data\n\
         write-data=__PATH__executable__/../..\n",
    );
    dir.write(
        &format!("{relative}/data/base/info.json"),
        format!(r#"{{"name": "base", "version": "{version}"}}"#),
    );
    dir.join(relative)
}

fn solid(width: u32, height: u32, color: [u8; 4]) -> RgbaImage {
    RgbaImage::from_pixel(width, height, Rgba(color))
}

fn png(image: &RgbaImage) -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    bytes.into_inner()
}
