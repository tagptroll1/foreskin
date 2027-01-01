# Architecture decisions

Fixed decisions for the port. Tasks follow these; changing one is its own decision, not a side
effect of a task.

## Goal

Same calculations, systems, UI and file formats as Foreman 2.0, as a native Rust app on Linux
and Windows. Where the C# has a bug that changes results, port the behavior as-is and note it
in `docs/porting.md` (the user decides on fixes later).

The C# source is upstream: <https://github.com/DanielKote/Foreman2> at rev
`f3dcc54805b3a49a7248a18ec3299a5235889d5d`. C# paths in the docs and code comments are in its
`Foreman/` and `ForemanTest/` directories.

## Crates

| Crate | Owns | Must not depend on |
|---|---|---|
| `foreskin-data` | Factorio data model (`model`), FOIC icon cache (`icons`), preset loading (`load`), preset import from Factorio (`import`) | egui, graph |
| `foreskin-graph` | Graph + nodes (`graph`, `nodes`), selectors, solver (`solver`), `.fjson` saves (`save`), editing session (`session`) | egui |
| `foreskin-map` | Planning map (Foreskin only): snapshot model and queries (`snapshot`), reading a save with the `foreskinmap` mod (`reader`), disk cache (`cache`), positions (`geometry`), entity sprites and their cache (`sprites`) | egui, graph |
| `foreskin-template` | Segment templates (Foreskin only): model (`model`), `.ftemplate` format (`file`), template library directory (`library`), tile rectangles (`geometry`), beacon reach and power stats of a repeating segment (`stats`) | egui, graph |
| `foreskin-update` | Update check (Foreskin only): versions in tag format (`version`), GitHub latest-release JSON (`release`), the HTTP lookup `check` (`lib.rs`), errors (`error`) | egui, graph |
| `foreskin-app` | egui/eframe UI only: canvas, panels, forms, settings store | - |
| `foreskin-mcp` | stdio MCP tool layer (`foreskin-mcp` binary, Foreskin only): hand-rolled JSON-RPC 2.0 (`protocol`), tool schemas (`schema`), tools over `Document`/`Session` (`tools`), timing and process numbers (`perf`). Reuses the app crate's `Document`, settings, paths and preset choice; reads the settings, never writes them | - |

Logic that does not need egui lives in data/graph so it is unit-tested there.

## Data model

- Typed ids: `ItemId(u32)`, `RecipeId(u32)`, ... index into `Vec`s owned by `DataCache`. No
  `Rc<RefCell<>>` object graphs. Name -> id lookups via `HashMap<String, Id>`.
- C# class hierarchies become structs + enums (e.g. one `Entity` struct with an `EntityKind`
  enum, node = common struct + `NodeKind` enum).
- All rates and amounts are `f64`, same as C#. Same constants, same order of operations where it
  changes rounding.
- Graph node ids are the C# `NodeID` integers (they are stored in `.fjson`).

## File formats (hard compat)

- `.fjson` graph saves: read save versions 7 and 8, write version 8, same JSON property names and
  structure as `Foreman/Serialization`. A file saved by Foreskin opens in Foreman and back.
- Presets: `<name>.json` (custom overrides), `<name>.pjson` (export data), `<name>.dat` (FOIC v1
  icon cache, zstd). Same reader/writer layout as `ForemanIconCacheFile.cs`.
- Factorio export uses the unchanged Lua mods in `assets/mods`.
- JSON: `serde` + `serde_json`.

## Solver

`good_lp` with the HiGHS backend. Same variables, constraints, objective coefficients and
connected-component split as `Models/Solver/*.cs`. Treat non-optimal status as "no solution"
(all rates 0, error logged), as C# does.

## Files on disk

- Bundled assets (read-only): directory found in this order: env `FORESKIN_ASSETS`, `<exe dir>`
  if it has `presets/`, `<exe dir>/../share/foreskin` (nix package), `<repo>/assets` (dev builds,
  via `CARGO_MANIFEST_DIR`). Holds `presets/`, `graphics/`, `mods/`, `baseCustom.json`.
- User data via the `directories` crate (`ProjectDirs::from("", "", "Foreskin")`):
  settings `config_dir/settings.json`, imported presets `data_dir/presets/`, log
  `data_dir/foreskin.log` (`data_dir/foreskin-mcp.log` for the MCP server). Preset list =
  bundled + user presets (user wins on name clash).
- Template library: `data_dir/templates/<slug>.ftemplate`, one JSON per template (`foreskin-template`),
  shared by all graphs.
- Settings: one serde struct with the same settings and defaults as
  `Properties/Settings.settings`, saved on change.
- Graph, plan and settings files are written to a temporary file beside the target and renamed
  over it, with an in-place write only when that temporary file cannot be created for a reason
  other than a full disk or quota.
- Map cache: `data_dir/maps/<save file stem>.fmapdata`, zstd-compressed serde JSON holding a
  format number (2), the save's path and modified time, and the snapshot. Used until Refresh, whatever the
  save's modified time (only format and path must match). Entity prototypes carry belt, inserter, beacon (supply distance, module slots,
  effectivity), electric pole (supply area, wire distance) and `electric` facts.
- Sprite cache: `data_dir/maps/sprites/<hash>.fsprites`, one per mod set (FNV-1a 64 of the sorted
  `name@version` lines), zstd-compressed: a `u32` header length, a JSON header (format, image
  sizes, entity and variant to image), then the PNG files. Built after a map read when missing or
  empty for the mod set; Refresh reuses a non-empty one. Without one the save is read again.
- Map plan: `<graph name>.fmap` next to the `.fjson` (`foo.fjson` -> `foo.fmap`), JSON
  `{"version": 1, "save_ref": {name, path}, "surfaces": {<surface name>: {entities: [...]}}}`.
  Written on every graph save, read when the graph is opened; unknown fields are ignored, a newer
  version or unreadable file is left alone (renamed to `.fmap.bak` if a new plan replaces it).
  The `.fjson` is untouched.
- Map export (temporary): the `foreskinmap` mod writes `<factorio user data>/script-output/foreskin-map/`:
  `sprites.jsonl` at data stage (one entity's sprite definitions per line), then one
  `surface-<index>.jsonl` per charted surface (one chunk per line) and `index.json`
  (mods, surfaces, prototypes, tile colors). The folder is removed before and after each read.

## UI

- `eframe` (current version in `Cargo.lock`), dark theme matching the screenshot in the epic
  (black top bar, dark grid canvas, light green nodes). Same labels, layout and colors as the C#
  forms (`*.Designer.cs` hold sizes, texts and colors).
- WinForms modal forms become egui `Window`s (modal where the C# form is `ShowDialog`).
- Native file dialogs: `rfd`. Images: `image` (PNG decode/encode).
- Icons: decoded from the preset `.dat` once, uploaded as egui textures, keyed by icon name.

## Errors and logging

`thiserror` in libraries, `anyhow` in the app. `log` facade; the app writes to the log file
(C# `ErrorLogging.cs` equivalent) and shows user-facing messages as in `UserMessages.cs`.

## Dependencies

Allowed without discussion: `serde`, `serde_json`, `thiserror`, `anyhow`, `log`, `zstd`, `image`,
`good_lp` (feature `highs`), `rfd`, `directories`, `eframe`/`egui`/`egui_extras`. Anything else:
say why in the task report.

`ureq` 3 (rustls with webpki roots and the `ring` provider; no native TLS, no `aws-lc-rs`, which
needs a C/cmake build) in `foreskin-update`, for the GitHub release check.

## Updates

`foreskin-update::check` fetches `GET https://api.github.com/repos/tagptroll1/foreskin/releases/latest`
(10 s timeout, no drafts or prereleases) and returns the release only when its version is newer
than the running one. The app checks on startup in a background thread when the setting
`CheckForUpdates` is on (default), and from the top bar button "Check for Updates". A newer release
is shown as an up arrow next to the version label that opens the "Update available" window. Tests
never use the network.

"Update now" in that window installs the release in place. `InstallKind` is detected from the exe
path, `FORESKIN_ASSETS` and what the exe's folder holds (`detect`, a pure fn): `Nix` (exe under
`/nix/store/`) and `Dev` (no `presets/` next to the exe, or `FORESKIN_ASSETS` set) only notify, no
button; `LinuxFolder` takes `foreskin-<ver>-linux-x86_64.tar.gz`, `WindowsFolder` the `.zip` and
`WindowsInstaller` (an `unins000.exe` in the folder) the `-setup.exe`.

- Before downloading, the release must have the file and a `SHA256SUMS` asset (`sha256sum`
  format, written by the release workflow) and the install folder and its parent must be writable;
  else it is an error.
- The download goes to `.foreskin-update-<name>` next to the install folder (the temp dir for the
  installer) and is hashed with SHA-256. A missing `SHA256SUMS` line or a mismatch is an error and
  deletes the download: nothing unchecked is ever installed.
- Linux: the tarball is unpacked to `<dir>.new`, its one top-level folder replaces `<dir>` by two
  renames (`<dir>` to `<dir>.old`, new tree to `<dir>`), then `.old` is removed. Until the first
  rename the old install is untouched; the running binary stays open. Windows zip: a running exe's
  folder cannot be renamed, so `foreskin.exe` becomes `foreskin.exe.old` and the folder's contents
  are replaced. Installer: the setup runs with `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART
  /CLOSEAPPLICATIONS` and `foreskin.iss` starts the app after a silent install.
- Restart (spawn the exe path from before the swap with the same arguments) and the setup both go
  through the Quit prompt for an unsaved graph. On every start `.new`, `.old`, `foreskin.exe.old`
  and download files are removed; failures are only logged.

Dependencies of `foreskin-update` for this: `sha2` (the checksum), `tar` + `flate2` (the Linux
tarball), `zip` (the Windows zip); no `tempfile` outside tests.

## Tests

Ported C# tests (same inputs, same expected numbers) are listed in `docs/porting.md`.
Fixtures: `tests/fixtures/`, `assets/presets/`. Integration tests that need a full preset load
the bundled Vanilla / Space Age preset.
