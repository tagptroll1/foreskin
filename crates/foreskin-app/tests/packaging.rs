//! The release bundle (`packaging/`) must give a folder the app finds its assets in.
#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use foreskin_app::paths::resolve_assets;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn run(command: &mut Command) {
    let status = command.status().unwrap();
    assert!(status.success(), "{command:?}: {status}");
}

fn bundle(system: &str, binary: &Path, dest: &Path) {
    run(Command::new("bash")
        .arg(repository().join("packaging/bundle.sh"))
        .arg(system)
        .arg(binary)
        .arg(dest));
}

/// Where the app started from `exe` looks, without the repository fallback of dev builds.
fn assets_of(exe: &Path) -> Option<PathBuf> {
    let exe = exe.canonicalize().unwrap();
    resolve_assets(None, exe.parent(), Path::new("/nonexistent/crates/app"))
}

#[test]
fn windows_bundle_is_self_contained() {
    let root = tempfile::tempdir().unwrap();
    let binary = root.path().join("built.exe");
    fs::write(&binary, "").unwrap();
    let dest = root.path().join("foreskin");
    bundle("windows", &binary, &dest);

    let exe = dest.join("foreskin.exe");
    assert_eq!(assets_of(&exe), Some(dest.canonicalize().unwrap()));
    for file in ["LICENSE.md", "README.md", "Foreman2.ico", "mods", "graphics"] {
        assert!(dest.join(file).exists(), "{file}");
    }
    assert!(!dest.join("install.sh").exists());
}

#[test]
fn linux_bundle_installs_and_uninstalls() {
    let root = tempfile::tempdir().unwrap();
    let binary = root.path().join("built");
    fs::write(&binary, "#!/bin/sh\necho started\n").unwrap();
    let dest = root.path().join("download folder");
    bundle("linux", &binary, &dest);
    assert_eq!(assets_of(&dest.join("foreskin")), Some(dest.canonicalize().unwrap()));
    // The release workflow adds the icon.
    fs::write(dest.join("foreskin.png"), "png").unwrap();

    let prefix = root.path().join("home dir/.local");
    // The user's own presets live here and must survive installing and uninstalling.
    let user_data = prefix.join("share/foreskin/presets");
    fs::create_dir_all(&user_data).unwrap();
    let install = |script: &Path, args: &[&str]| {
        run(Command::new("sh").arg(script).args(args).env("PREFIX", &prefix));
    };
    install(&dest.join("install.sh"), &[]);
    // A second run is an upgrade.
    install(&dest.join("install.sh"), &[]);

    let bin = prefix.join("bin/foreskin");
    let output = Command::new(&bin).output().unwrap();
    assert_eq!(output.stdout, b"started\n");
    let app = prefix.join("lib/foreskin").canonicalize().unwrap();
    assert_eq!(assets_of(&bin), Some(app.clone()));
    let desktop = prefix.join("share/applications/foreskin.desktop");
    let entry = fs::read_to_string(&desktop).unwrap();
    assert!(entry.contains(&format!("Exec=\"{}\"", bin.display())), "{entry}");
    let icon = prefix.join("share/icons/hicolor/256x256/apps/foreskin.png");
    assert!(icon.is_file());

    install(&app.join("install.sh"), &["--uninstall"]);
    for gone in [&app, &bin, &desktop, &icon] {
        assert!(fs::symlink_metadata(gone).is_err(), "{}", gone.display());
    }
    assert!(user_data.is_dir());
}
