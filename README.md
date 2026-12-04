# Foreskin

Production flowchart planner for [Factorio](https://www.factorio.com/), written in Rust.
Native app for Linux and Windows.

Foreskin is a port of [Foreman 2.0](https://github.com/DanielKote/Foreman2) (C#/WinForms).
It keeps the same calculations, solver model, node types, UI layout and file formats:

- Graph saves (`.fjson`) open in both apps.
- Presets (`.json` + `.pjson` + `.dat` icon cache) are shared, imported from Factorio with the same
  export mod (`assets/mods`).

> Status: early port. See `docs/porting.md` for what is done.

## Usage

Run `foreskin` (`foreskin.exe` on Windows). The Factorio 2.0 Vanilla preset loads by default.
Click **Add Item** or **Add Recipe** to place the first node, then drag from a node's item tabs to
add linked nodes. Middle or right mouse drag pans, scroll zooms, left drag selects.

Full usage guide (nodes, recipe editor, presets, settings): same as Foreman 2.0, see
[the Foreman README](reference/foreman2/README.md) until Foreskin has its own.

## Build

Needs stable Rust, cmake and a C++ compiler (the HiGHS LP solver builds from source).

```sh
cargo run --release -p foreskin-app
```

NixOS / nix: `nix develop` gives the toolchain and runtime libs, `nix build` builds the app.
Linux (non-nix) also needs `libxkbcommon-dev libwayland-dev` and the xcb dev packages.

Test: `cargo test --workspace`. Lint: `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo fmt --check`.

## Layout

| Path | What |
|---|---|
| `crates/foreskin-data` | Factorio data model, preset loading, FOIC icon cache |
| `crates/foreskin-graph` | Production graph, nodes, LP solver, `.fjson` saves |
| `crates/foreskin-app` | egui desktop app (`foreskin` binary) |
| `assets/` | Bundled presets, graphics, Factorio export mods (shipped next to the binary) |
| `tests/fixtures/` | Test data from Foreman (Pyanodon / SE+Krastorio presets, sample graphs) |
| `reference/foreman2/` | C# source being ported (read-only, removed when the port is done) |

## Releases

Push a `vX.Y.Z` tag: GitHub Actions builds Linux and Windows zips and attaches them to a draft
release.

## License

[Blue Oak Model License 1.0.0](LICENSE.md), same as Foreman 2.0.
Original Foreman: (c) 2014 Nick Powell, (c) 2021 Daniel Kotes and contributors.
Factorio assets in presets belong to Wube Software.
