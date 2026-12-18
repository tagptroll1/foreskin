# CLAUDE.md

Foreskin = Rust port of Foreman 2.0 (C#/WinForms Factorio flowchart planner). Goal: same
calculations, systems, UI and file formats, native egui app on Linux + Windows.

## Port rules

- Source of truth: upstream Foreman 2.0, <https://github.com/DanielKote/Foreman2> at rev
  `f3dcc54805b3a49a7248a18ec3299a5235889d5d`. Read the C# file there before changing ported
  behavior.
- Same behavior, idiomatic Rust: keep formulas, solver model, defaults, UI text and colors; do not
  copy C# class hierarchies 1:1 (enums + structs, ids + arenas instead of object graphs).
- File compat is a hard requirement: `.fjson` saves (read v7+, write v8), preset `.json` / `.pjson`,
  FOIC `.dat`. Fixtures in `tests/fixtures/` and `assets/presets/` are the golden tests.
- Fixed design decisions (crates, ids, formats, solver, paths, deps): `docs/architecture.md`.
- Map of what is ported where: `docs/porting.md`. Update it in the same change.
- No file near 1000 lines; split by responsibility before ~600.
- Comments explain why, short. No `unsafe` (workspace lint forbids it).

## Crates

- `foreskin-data`: data model + preset/icon loading. No UI deps.
- `foreskin-graph`: graph, nodes, solver (good_lp + HiGHS), `.fjson`. No UI deps.
- `foreskin-template`: segment templates (model, `.ftemplate` library, beacon/power stats). Depends on `foreskin-map`; no UI or graph deps.
- `foreskin-update`: GitHub latest-release check (version compare, release JSON, `ureq`). No UI or graph deps.
- `foreskin-app`: egui/eframe app. Logic that can live in data/graph goes there (testable).

## Commands

- `nix develop` (toolchain, cmake, runtime libs), then `cargo test --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
- Run: `cargo run -p foreskin-app`.
- Release: bump the workspace `version` in `Cargo.toml` (`0.7.0` -> tag/label `v0.7`, `0.7.1` -> `v0.7.1`); CI tags it. Never push tags by hand.

## Verifying work (hub)

- Verify behaviour by adding or extending a test in this project's own suite, then run
  `hub check <project>` (named checks from the hub registry, same commands the gate runs).
- No scratch scripts or throwaway programs. If a test truly cannot express it, the script never
  lands in the diff.
- A change is done when a test proves it and the required checks pass.
