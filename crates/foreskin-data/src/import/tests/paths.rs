use std::fs;
use std::path::{Path, PathBuf};

use super::{TempDir, fake_install};
use crate::import::name::{NameStatus, check_preset_name, filter_preset_name, name_status};
use crate::import::paths::*;
use crate::import::{ImportError, Platform, SystemPaths};

fn vdf(libraries: &[&Path]) -> String {
    let entry = |path: &&Path| format!("\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n", path.display());
    let entries: String = libraries.iter().map(entry).collect();
    format!("\"libraryfolders\"\n{{\n{entries}}}\n")
}

#[cfg(unix)]
#[test]
fn linux_installs_are_found_once() {
    let tree = TempDir::new("linux");
    let home = tree.join("home");
    let steam = tree.join("home/.local/share/Steam");
    let library = tree.join("library");
    fake_install(&tree, "home/.local/share/Steam/steamapps/common/Factorio", "2.0.28");
    fake_install(&tree, "library/steamapps/common/Factorio", "2.0.28");
    tree.write(
        "home/.local/share/Steam/steamapps/libraryfolders.vdf",
        vdf(&[&steam, &library, &tree.join("empty")]),
    );
    // User data only: no install.
    tree.write("home/.factorio/mods/mod-list.json", "{}");
    fs::create_dir_all(home.join(".steam")).unwrap();
    std::os::unix::fs::symlink(&steam, home.join(".steam/steam")).unwrap();

    let system = SystemPaths::linux(Some(home.clone()));
    assert_eq!(
        system.install_locations(),
        [
            home.join(".steam/steam/steamapps/common/Factorio"),
            library.join("steamapps/common/Factorio"),
        ]
    );
    assert_eq!(system.default_mods_dir(), Some(home.join(".factorio/mods")));
}

#[test]
fn linux_standalone_install_in_the_factorio_directory() {
    let tree = TempDir::new("standalone");
    let install = fake_install(&tree, ".factorio", "2.0.28");
    let system = SystemPaths::linux(Some(tree.path().to_path_buf()));
    assert_eq!(system.install_locations(), [install]);
    assert!(SystemPaths::linux(None).install_locations().is_empty());
}

#[test]
fn windows_installs_come_from_program_files_and_steam_libraries() {
    let tree = TempDir::new("windows");
    let library = tree.join("library");
    tree.write("pf/Factorio/config-path.cfg", "config-path=x\n");
    tree.write("library/steamapps/common/Factorio/config-path.cfg", "config-path=x\n");
    // An executable alone does not make a Windows install (as in C#).
    tree.write("other/steamapps/common/Factorio/bin/x64/factorio.exe", "");
    tree.write(
        "steam/steamapps/libraryfolders.vdf",
        vdf(&[&library, &tree.join("other")]),
    );

    let system = SystemPaths::windows(
        Some(tree.join("appdata")),
        Some(tree.join("pf")),
        Some(tree.join("steam")),
    );
    assert_eq!(
        system.install_locations(),
        [tree.join("pf/Factorio"), library.join("steamapps/common/Factorio")]
    );
    assert_eq!(system.default_mods_dir(), Some(tree.join("appdata/Factorio/mods")));
    assert_eq!(
        system.executable_path(Path::new("f")),
        Path::new("f/bin/x64/factorio.exe")
    );
}

#[test]
fn steam_library_paths_are_unescaped() {
    let tree = TempDir::new("vdf");
    tree.write(
        "steamapps/libraryfolders.vdf",
        "\"libraryfolders\"\n{\n\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t\"label\"\t\t\"\"\n}\n",
    );
    assert_eq!(steam_libraries(tree.path()), [PathBuf::from(r"D:\SteamLibrary")]);
}

#[cfg(unix)]
#[test]
fn linux_finds_libraries_from_config_capitalised_steamapps_and_drives() {
    let tree = TempDir::new("libraries");
    let home = tree.join("home");
    let steam = tree.join("home/.local/share/Steam");
    let listed = tree.join("mnt/bigboi/SteamLibrary");
    // Current Steam: the list in `config`, its copy in a capitalised `Steamapps`.
    tree.write(
        "home/.local/share/Steam/config/libraryfolders.vdf",
        vdf(&[&steam, &listed]),
    );
    tree.write(
        "home/.local/share/Steam/Steamapps/libraryfolders.vdf",
        vdf(&[&steam, &listed]),
    );
    fake_install(&tree, "mnt/bigboi/SteamLibrary/steamapps/common/Factorio", "2.1.25");
    // Not listed by Steam: a library on another drive, with a lower-case folder.
    fake_install(&tree, "mnt/games/SteamLibrary/steamapps/common/factorio", "2.0.28");
    fake_install(&tree, "media/usb/steamapps/common/Factorio", "2.0.28");

    let system = SystemPaths {
        mount_roots: vec![tree.join("mnt"), tree.join("media")],
        ..SystemPaths::linux(Some(home))
    };
    assert_eq!(steam_libraries(&steam), [steam.clone(), listed.clone()]);
    assert_eq!(
        system.install_locations(),
        [
            listed.join("steamapps/common/Factorio"),
            tree.join("mnt/games/SteamLibrary/steamapps/common/factorio"),
            tree.join("media/usb/steamapps/common/Factorio"),
        ]
    );
}

#[test]
fn registry_output_gives_the_steam_path() {
    let output = "\r\nHKEY_CURRENT_USER\\SOFTWARE\\Valve\\Steam\r\n    SteamPath    REG_SZ    c:/program files (x86)/steam\r\n\r\n";
    assert_eq!(
        parse_registry_value(output, "SteamPath").as_deref(),
        Some("c:/program files (x86)/steam")
    );
    assert_eq!(parse_registry_value("ERROR: not found", "SteamPath"), None);
}

#[test]
fn config_path_strings_are_expanded() {
    let linux = SystemPaths::linux(Some(PathBuf::from("/home/u")));
    let windows = SystemPaths::windows(Some(PathBuf::from("/appdata")), None, None);
    let install = Path::new("/games/factorio");
    let expand = |system: &SystemPaths, text: &str| process_path_string(system, text, install);

    assert_eq!(expand(&linux, ".factorio"), install);
    assert_eq!(expand(&linux, ".factorio/data"), install.join("data"));
    assert_eq!(expand(&linux, "__PATH__executable__"), install.join("bin/x64"));
    assert_eq!(
        expand(&linux, "__PATH__executable__/../../config"),
        install.join("config")
    );
    assert_eq!(
        expand(&linux, r"__PATH__executable__\..\..\config"),
        install.join("config")
    );
    assert_eq!(
        expand(&linux, "__PATH__system-write-data__"),
        Path::new("/home/u/.factorio")
    );
    assert_eq!(
        expand(&windows, "__PATH__system-write-data__/config"),
        Path::new("/appdata/Factorio/config")
    );
    assert_eq!(expand(&linux, "somewhere"), install);
}

#[test]
fn user_data_path_follows_the_config_files() {
    let tree = TempDir::new("userdata");
    let system = SystemPaths::linux(Some(tree.join("home")));
    let install = fake_install(&tree, "game", "2.0.28");
    assert_eq!(user_data_path(&system, &install), Ok(install.clone()));

    // A Steam install keeps everything in the system directory.
    tree.write(
        "steam/config-path.cfg",
        "config-path=__PATH__system-write-data__/config\r\n",
    );
    let steam = tree.join("steam");
    assert_eq!(user_data_path(&system, &steam), Err(UserPathError::NoConfigIni));
    tree.write(
        "home/.factorio/config/config.ini",
        "[path]\r\nwrite-data=__PATH__system-write-data__\r\n",
    );
    assert_eq!(user_data_path(&system, &steam), Ok(tree.join("home/.factorio")));

    assert_eq!(
        user_data_path(&system, &tree.join("nothing")),
        Err(UserPathError::NoConfigPath)
    );
}

#[test]
fn mods_dir_prefers_a_valid_manual_choice() {
    let tree = TempDir::new("mods");
    let system = SystemPaths::linux(Some(tree.join("home")));
    let install = fake_install(&tree, "game", "2.0.28");
    tree.write("chosen/mod-list.json", "{}");
    let chosen = tree.join("chosen");
    let found = |install: &Path, manual: Option<&Path>| mods_dir(&system, install, manual);

    assert_eq!(found(&install, Some(&chosen)).unwrap(), chosen);
    assert_eq!(
        found(&install, Some(&tree.join("empty"))).unwrap(),
        install.join("mods")
    );
    assert_eq!(found(&install, None).unwrap(), install.join("mods"));

    let broken = tree.join("broken");
    assert!(matches!(found(&broken, None), Err(ImportError::ModsFolderNotFound)));
    tree.write("home/.factorio/mods/mod-list.json", "{}");
    assert_eq!(found(&broken, None).unwrap(), tree.join("home/.factorio/mods"));
}

#[test]
fn browsed_folders_are_normalised_to_the_install_root() {
    let tree = TempDir::new("normalize");
    let install = fake_install(&tree, "game", "2.0.28");
    for selected in ["game", "game/bin", "game/bin/x64"] {
        let found = normalize_install_path(Platform::Linux, &tree.join(selected));
        assert_eq!(found, Some(install.clone()), "{selected}");
    }
    assert_eq!(normalize_install_path(Platform::Linux, tree.path()), None);
    assert_eq!(normalize_install_path(Platform::Windows, &install), None);
}

#[test]
fn typed_install_location_is_checked() {
    let tree = TempDir::new("typed");
    let install = fake_install(&tree, "game", "2.0.28");
    let resolve = |path: &Path| resolve_install_path(Platform::Linux, path);

    assert_eq!(resolve(&install).unwrap(), install);
    assert!(matches!(
        resolve(&tree.join("missing")),
        Err(ImportError::InstallDirMissing)
    ));
    assert!(matches!(resolve(tree.path()), Err(ImportError::ExecutableMissing)));
    let with_separator = PathBuf::from(format!("{}/", install.join("bin/x64").display()));
    assert_eq!(resolve(&with_separator).unwrap(), install);
    // C# quirk: without the separator it climbs one level too far.
    assert!(matches!(
        resolve(&install.join("bin/x64")),
        Err(ImportError::ExecutableMissing)
    ));
}

#[test]
fn only_factorio_2_0_7_or_newer_is_accepted() {
    let tree = TempDir::new("version");
    let check = |version: &str| {
        let install = fake_install(&tree, version, version);
        validate_install(Platform::Linux, &install).map_err(|e| e.to_string())
    };
    let version = check("2.0.7").unwrap();
    assert_eq!(version.bundled_mod_name("foremanexport"), "foremanexport_2.0.0");
    assert!(check("2.1.0").is_ok());
    assert_eq!(
        check("2.0.6").unwrap_err(),
        "Factorio version (2.0.6) can not be used with Foreskin. Please use Factorio 2.0.7 or newer."
    );
    assert!(check("1.1.110").unwrap_err().starts_with("Factorio Version below 2.0"));
    assert!(check("3.0.0").unwrap_err().starts_with("Factorio Version 3.x+"));
    let missing = validate_install(Platform::Linux, &tree.join("none")).unwrap_err();
    assert!(missing.to_string().starts_with("Could not find factorio.exe."));
}

#[test]
fn preset_names_are_filtered_and_checked() {
    assert_eq!(filter_preset_name("My: mods/(v2)_å-1.0!"), "My mods(v2)_å-1.0");
    let existing = ["Space Age"];
    assert_eq!(name_status("abcd", existing), NameStatus::TooShort);
    assert_eq!(name_status("space age", existing), NameStatus::InUse);
    assert_eq!(name_status("Mine too", existing), NameStatus::Free);
    assert!(matches!(
        check_preset_name("abcd", existing),
        Err(ImportError::NameTooShort)
    ));
    assert!(matches!(
        check_preset_name("factorio 2.0 vanilla", existing),
        Err(ImportError::DefaultPresetName)
    ));
    assert!(check_preset_name("SPACE AGE", existing).unwrap());
    assert!(!check_preset_name("Mine too", existing).unwrap());
}
