# Foreskin

Production flowchart planner for [Factorio](https://www.factorio.com/), written in Rust.
Native app for Linux and Windows.

Foreskin is a port of [Foreman 2.0](https://github.com/DanielKote/Foreman2) (C#/WinForms).
It keeps the same calculations, solver model, node types, UI layout and file formats:

- Graph saves (`.fjson`) open in both apps.
- Presets (`.json` + `.pjson` + `.dat` icon cache) are shared, imported from Factorio with the same
  export mod (`assets/mods`).

What differs from Foreman, including what is still missing, is listed in
[`docs/porting.md`](docs/porting.md).

## Install

Download the file for your system from the Releases page.

- **Windows**: run `foreskin-<version>-windows-x86_64-setup.exe`, or unpack the `.zip` and run
  `foreskin.exe`. The files are not signed, so SmartScreen may ask: **More info**, **Run anyway**.
- **Linux** (x86_64, glibc 2.35 or newer, e.g. Ubuntu 22.04, Debian 12, Fedora 36, Arch): unpack
  the `.tar.gz` and run `./foreskin`, or `./install.sh` to add it to the application menu
  (`./install.sh --uninstall` removes it). File dialogs need an XDG desktop portal, which common
  desktops include.
- **NixOS / nix**: the Linux download does not run on NixOS; use `nix build`.

Foreskin updates itself (the up arrow next to the version, then **Update now**), except the Nix
package.

Keep the files next to the binary: they hold the bundled presets, graphics and export mods. To
build by hand see [Build](#build).

The Factorio 2.0 Vanilla and Space Age presets are included. Vanilla loads by default. For a
modded game, [import a preset](#presets).

### Where your files are

| What | Linux | Windows |
|---|---|---|
| Settings | `~/.config/foreskin/settings.json` | `%APPDATA%\Foreskin\config\settings.json` |
| Imported presets | `~/.local/share/foreskin/presets/` | `%APPDATA%\Foreskin\data\presets\` |
| Saved graphs (default) | `~/.local/share/foreskin/Saved Graphs/` | `%APPDATA%\Foreskin\data\Saved Graphs\` |
| Exported images (default) | `~/.local/share/foreskin/Exported Graphs/` | `%APPDATA%\Foreskin\data\Exported Graphs\` |
| Log | `~/.local/share/foreskin/foreskin.log` | `%APPDATA%\Foreskin\data\foreskin.log` |

`XDG_CONFIG_HOME` and `XDG_DATA_HOME` move the Linux folders. Set `FORESKIN_ASSETS` if the
bundled files are somewhere else.

## Usage

Click **Add Item** or **Add Recipe** to place the first node. Then drag from an ingredient or
product tab of a node to add linked nodes, or use the two buttons again for unconnected ones.
Letting go of a dragged link on empty space lets you pick a recipe, or a source, passthrough or
output node. Hints about what you can do appear in the top left corner of the graph.

### Mouse

| Action | Does |
|---|---|
| Middle drag, or right drag on empty space | Pan (middle drag also works during other drags) |
| Wheel | Zoom about the pointer |
| Left drag on empty space | Select a group; with Ctrl add to the selection, with Alt remove from it |
| Ctrl / Alt + click on a node | Toggle it in / remove it from the selection |
| Left drag on a node | Move it, or the selection; Shift locks to one axis |
| Left click on a node | Open the flow or recipe editor |
| Drag from an item tab | Create a link or a new node; right click cancels |
| Ctrl + let go of a dragged link | Create a passthrough node without asking |
| Ctrl + drag from a tab of several selected passthrough nodes | Create a connected set of passthroughs (to lay a bus) |
| Right click | Menu for the node, item tab, warning sign, annotation or empty space |
| Double click on an annotation | Edit it |

### Keyboard

| Key | Does |
|---|---|
| Ctrl+S | Save |
| Ctrl+C, Ctrl+X, Ctrl+V | Copy, cut, paste nodes; pasted nodes become the selection |
| Delete | Delete the selection (asks first for more than 10 nodes) |
| Arrows | Move the selection by a minor grid step; with Shift by a major one |
| W, A, S, D | Pan; with Shift five times as fast |
| Space | Show or hide the gridlines |
| Escape | Close a chooser or editor, cancel Add Shape |

### Top bar

- **New Graph** clears the graph. Your save file is not touched until you save over it.
- **Save**, **Save As**, **Load**: graph files (`.fjson`). There is no auto save, so save often.
- **Import Graph** adds a saved graph into the current one. For large factories, plan the parts
  in separate files and import them into a final graph.
- **Autoconnect** links unconnected inputs to matching outputs. **Align Selected** snaps the
  selected nodes to the grid.
- **Gridlines**: minor and major grid sizes, nodes snap to them.
- **Base Time** sets the time unit of all rates.
- **Icon View** draws nodes as large icons.
- **Show Graph Summary** lists buildings, power, items, fluids and key nodes, with filters and
  sorting. "Copy as text" puts the table on the clipboard as CSV.
- **Pause all calculations** stops recalculating after every change. Use it while editing very
  large graphs and turn it off when done.

### Choosing items and recipes

The chooser looks like the Factorio one.

- The added extraction and power group holds mining, pumping, heat and electricity "recipes".
- The filter searches internal and translated names. For recipes it also searches ingredients
  and products unless **Recipe Only** is on.
- **Ignore Assembler** also lists recipes without an enabled machine (dark yellow).
  **Show Disabled** lists disabled recipes (dark red). Unavailable objects, shown only when
  enabled in the settings, are light purple.
- When opened for an item, **Ingredient**, **Product** and **Fuel** filter by how the recipe
  uses it.
- Click picks, Shift+click keeps the chooser open. Right click on a recipe enables or disables
  it.
- The lower buttons add source, passthrough, output, spoil and plant nodes.

### Nodes

Source nodes are inputs, output nodes are outputs, passthrough nodes limit or tidy flows, and
recipe, spoil and plant nodes do the work. A node's flow or building count is **Auto** (solved
from the graph) until you set it to **Fixed**; fixed nodes have a darker background.

Item tabs are grey, red when not connected, golden when over supplied. A node border is red
when its fixed amount cannot be reached, and golden when it overproduces or an output is
unconnected; the two numbers are then the amount consumed and produced.

A warning sign marks disabled or unobtainable recipes and buildings (orange flag) and errors
such as objects missing from the preset (orange node). Hover it to read the problems, right
click it to pick a fix, left click it to apply all fixes (for errors this often deletes the
node).

The node menu deletes or flips nodes, auto connects them, marks key nodes, copies recipe node
options and pastes the parts you choose, applies default assemblers and modules, and toggles
the simple drawing of passthrough nodes (a plain line, without dots in exported images).

### Recipe editor

Pick the assembler, its fuel, modules, and a beacon with its modules. Click a module to add it
(right click fills all slots), click an added one to remove it (right click removes all of that
kind). Red entries are not available in normal play but still work.

To fix the number of buildings, switch from **Auto** to **Fixed**. With too little input the node
shows less. Reactors have a neighbour count for the neighbour bonus.

Beacon values: the number of beacons affecting each building (used for the bonuses), beacons
placed per assembler, and additional beacons. Total beacons = per assembler x assemblers +
additional; the last two only change the beacon total and power.

### Text and shapes

Right click on empty space for **Add Text** and **Add Shape**. Drag annotations to move them,
drag their handles to resize, double click to change text, colors and borders.

## Settings

### Presets

The Presets tab shows the current preset, the others, and the mods and difficulty of each.
**Use This Preset** (or double click) switches. With two or more presets, **Compare Presets**
shows what differs between two of them, for example after a mod update.

To import a preset, set up Factorio as you want it (a new game with default options would match
the preset), exit Factorio, then press **Import New Preset From Factorio**:

- **Factorio Location**: the install folder holding `bin` and `data`. Steam installs are listed
  under "Detected" (Linux: every library Steam lists, plus `SteamLibrary` folders on drives under
  `/mnt`, `/media` and `/run/media/$USER`;
  Windows: the Steam libraries and `Program Files`).
  On NixOS, Foreskin runs Factorio through `steam-run` (comes with `programs.steam.enable`).
- **Mod Folder Location**: leave blank to find it (`~/.factorio/mods` or
  `%APPDATA%\Factorio\mods`, unless Factorio is set up otherwise).
- **Preset Name**, then **Import**. Factorio runs in the background to export its data.

Foreman presets can be used by copying their three files into the presets folder. There is no
delete button yet: remove those three files to delete an imported preset.

### Enabled Objects

Choose which buildings, modules, recipes and qualities are enabled, for example to plan for one
science tier. Check them one by one (with a filter), press **Assign based on science packs**, or
**Load from save** to take them from a Factorio save. Unavailable objects (not obtainable in
normal play) can be shown, but are best left off.

### Graph Options

- **Level of detail**: Low shows the recipe name, Medium adds assembler, beacon, modules and
  building count, High adds percentages.
- **Maximum number of graphical objects**: with more nodes than this on screen, or zoomed far
  out, nodes are drawn simply. Lower it if drawing is slow.
- **Icon Size in icon view**, **Maximum Quality Steps**, **Enable Dark Mode** (graph only).
- **Draw arrows** on links, and **Dynamic link-width** (width follows the amount; items and
  fluids are scaled separately).
- **Abbreviate science packs** hides packs implied by a higher one. **Show recipe tool tip**,
  **Round building count** (display only), **Lock recipe editor to top left corner**,
  **Flag over or under supplied nodes**.
- **Guide-Arrows** point to off screen nodes with errors, warnings, missing links or wrong
  supply.
- **Defaults** for new nodes: assembler and module choice, direction (inputs below or above),
  smart direction (follows where you drag to), simple passthrough nodes.
- **Advanced**: extra productivity on all nodes (not only miners), unavailable items, barreling
  and crating recipes, and solver options. Leave them off unless you need them.

## Exporting the graph

**Export Image** saves the graph as a PNG: choose the file, scale (1x is usually enough),
transparent background and whether to limit it to the view. The grid is not exported. Images
are raster, so very large graphs make very large files; export parts of a big factory instead.

## MCP server

`foreskin-mcp` lets an LLM client (Claude Code, Claude Desktop, ...) build production graphs:
load a preset, search items and recipes, add and edit nodes, links, rates, assemblers, modules,
beacons and fuel, solve, and save a `.fjson` you then open in Foreskin. It is a separate program
speaking [MCP](https://modelcontextprotocol.io) over stdio; it has no link to a running app and
only reads the app's settings (current preset, new graph defaults). Node graphs only, not the map.
It logs to `foreskin-mcp.log` next to the app's log.

```sh
claude mcp add foreskin -- foreskin-mcp
```

From a checkout: `claude mcp add foreskin -- cargo run --release -q -p foreskin-mcp`.

Tools (ids are the node and link numbers `get_graph` shows; items and recipes go by internal
name; rates are in the graph's rate unit, named in every result):

| Tool | Does |
|---|---|
| `list_presets` | Presets and the app's current one |
| `new_graph`, `open_graph`, `save_graph` | Start, open or save the graph (one graph is open at a time) |
| `search_items`, `search_recipes` | Find internal names; recipes with ingredients, products, time, machines |
| `get_graph`, `solve` | All nodes, links, rates, errors and warnings (`solve` solves first) |
| `add_node`, `add_link`, `delete_nodes`, `delete_link`, `auto_connect` | Build the graph |
| `set_node` | Rate and rate type, direction, low priority, key node, position |
| `set_recipe_node` | Assembler, fuel, modules, beacon and its modules, extra productivity |
| `apply_fix` | A fix a node offers for an error or warning |
| `perf_stats`, `perf_benchmark`, `perf_scale_graph` | Performance work: CPU, memory and time per tool call; timing of solve, view building, save and load; bigger graphs to stress them |

Typical flow: `new_graph` -> `search_items` -> `add_node` a consumer of what you want and
`set_node` its rate -> `add_node` recipe nodes connected to its inputs, going upstream ->
`add_node` suppliers for raw resources -> `solve` -> `save_graph`. Ask for example "Plan
60 electronic circuits a minute and save it to ~/circuits.fjson".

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
| `crates/foreskin-data` | Factorio data model, preset loading and import, FOIC icon cache |
| `crates/foreskin-graph` | Production graph, nodes, LP solver, `.fjson` saves |
| `crates/foreskin-app` | egui desktop app (`foreskin` binary) |
| `crates/foreskin-mcp` | MCP server for LLM clients (`foreskin-mcp` binary) |
| `assets/` | Bundled presets, graphics, Factorio export mods (shipped next to the binary) |
| `tests/fixtures/` | Test data from Foreman (Pyanodon / SE+Krastorio presets, sample graphs) |

## Releases

Bump `version` in the `[workspace.package]` table of `Cargo.toml` and push to main: GitHub Actions
tags `vX.Y` (the patch is shown only when it is not 0, e.g. `v0.7.1`), builds the Linux `.tar.gz`, the
Windows `.zip` and the Windows installer and publishes them as a release. The editor's top bar shows
the same version. To get the files without a release, run the
**Release** workflow by hand (Actions tab, or `gh workflow run release.yml`) and download its
artifacts; they can be shared directly. `packaging/` holds the bundle script and installers.

## License

[Blue Oak Model License 1.0.0](LICENSE.md), same as Foreman 2.0.
Original Foreman: (c) 2014 Nick Powell, (c) 2021 Daniel Kotes and contributors.
Factorio assets in presets belong to Wube Software.
