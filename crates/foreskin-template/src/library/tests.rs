use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use super::*;
use crate::model::{Axis, Repeat};
use crate::testing::{assembler, template};

/// A fresh empty directory path (not created) under the system temp dir.
fn temp_dir() -> PathBuf {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("foreskin-template-test-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn sample(name: &str) -> Template {
    let repeat = Some(Repeat {
        axis: Axis::Horizontal,
        period: 6,
    });
    template(name, vec![assembler(1, 0, 0, "electronic-circuit")], repeat)
}

#[test]
fn slugs() {
    assert_eq!(slug("Green Circuit (x2)!"), "green-circuit-x2");
    assert_eq!(slug("  --A__b  "), "a-b");
    assert_eq!(slug("???"), "template");
}

#[test]
fn round_trip_creates_the_dir_and_keeps_the_stem() {
    let dir = temp_dir();
    let library = Library::new(dir.join("templates"));
    assert!(library.list().unwrap().is_empty());
    let template = sample("Green circuit");
    let stem = library.save(&template).unwrap();
    assert_eq!(stem, "green-circuit");
    assert_eq!(library.load(&stem).unwrap(), template);

    // Saving a loaded template again keeps its stem, also after a rename.
    library.rename(&stem, "Blue circuit").unwrap();
    let renamed = library.load(&stem).unwrap();
    assert_eq!(renamed.name, "Blue circuit");
    library.save_as(&stem, &renamed).unwrap();
    assert_eq!(library.list().unwrap().len(), 1);

    let leftovers = fs::read_dir(library.dir()).unwrap().count();
    assert_eq!(leftovers, 1, "no temp file stays behind");
    library.delete(&stem).unwrap();
    assert!(library.list().unwrap().is_empty());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_file_is_versioned_pretty_json() {
    let json = file::to_json(&sample("A")).unwrap();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["version"], 1);
    assert_eq!(value["repeat"]["axis"], "horizontal");
    assert!(json.contains('\n'));
    let none = file::to_json(&Template::default()).unwrap();
    assert!(none.contains(r#""repeat": null"#));
}

#[test]
fn a_newer_version_is_refused_and_never_overwritten() {
    let dir = temp_dir();
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("later.ftemplate");
    let later = r#"{"version": 2, "name": "Later"}"#;
    fs::write(&path, later).unwrap();
    let library = Library::new(&dir);

    let error = library.load("later").unwrap_err();
    assert_eq!(error.to_string(), "Made by a newer Foreskin");
    assert!(matches!(file::from_json(later), Err(FileError::Newer(2))));
    assert!(library.save_as("later", &sample("Mine")).is_err());
    assert!(library.rename("later", "Mine").is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), later);
    // save() does not reuse its stem either.
    assert_eq!(library.save(&sample("Later")).unwrap(), "later-2");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn unknown_fields_are_ignored() {
    let json = r#"{"version": 1, "name": "X", "colour": "red", "entities": [],
        "prototypes": {"beacon": {"kind": "beacon", "tint": 1, "beacon_supply_distance": 3.0}},
        "repeat": {"axis": "vertical", "period": 4, "gap": 1}}"#;
    let template = file::from_json(json).unwrap();
    assert_eq!(template.name, "X");
    assert_eq!(
        template.repeat,
        Some(Repeat {
            axis: Axis::Vertical,
            period: 4
        })
    );
    assert_eq!(template.prototypes["beacon"].beacon_supply_distance, Some(3.0));
}

#[test]
fn a_slug_clash_gets_a_number() {
    let dir = temp_dir();
    let library = Library::new(&dir);
    assert_eq!(library.save(&sample("Green circuit")).unwrap(), "green-circuit");
    assert_eq!(library.save(&sample("green  CIRCUIT")).unwrap(), "green-circuit-2");
    assert_eq!(library.save(&sample("Green-circuit")).unwrap(), "green-circuit-3");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn list_is_sorted_by_name_and_skips_broken_files() {
    let dir = temp_dir();
    let library = Library::new(&dir);
    library.save(&sample("Beta")).unwrap();
    library.save(&sample("Alpha")).unwrap();
    fs::write(dir.join("broken.ftemplate"), "{ not json").unwrap();
    fs::write(dir.join("notes.txt"), "hello").unwrap();
    let entries = library.list().unwrap();
    let found: Vec<_> = entries
        .iter()
        .map(|e| (e.stem.as_str(), e.template.name.as_str()))
        .collect();
    assert_eq!(found, [("alpha", "Alpha"), ("beta", "Beta")]);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn stems_cannot_leave_the_directory() {
    let library = Library::new(temp_dir());
    assert!(matches!(library.load("../x"), Err(LibraryError::Stem(_))));
    assert!(matches!(library.delete(""), Err(LibraryError::Stem(_))));
}
