# Porting map

Upstream: <https://github.com/DanielKote/Foreman2> at rev
`f3dcc54805b3a49a7248a18ec3299a5235889d5d`. C# paths below are relative to its `Foreman/`
directory (tests: `ForemanTest/`). Status: todo / wip / done.

| C# area | Rust | Status |
|---|---|---|
| `DataCaching/DataTypes/*` (items, recipes, entities, quality, tech) | `foreskin-data::model` | done |
| `DataCaching/DataCache.cs`, `InfoPackageClasses.cs`, `Loading/DataCache{Store,Bootstrap,ImportHandlers,FluidLimits,RecipeFilters}.cs` | `foreskin-data::model` (`LoadAllData` belongs to `load`) | done |
| `DataCaching/ForemanIconCacheFile.cs`, `IconCache.cs` (FOIC `.dat`) | `foreskin-data::icons` | wip (missing M11) |
| `DataCaching/Loading/{PresetDataLoader,EntityDataLoader,PresetLoadSession,PresetCraftingCompatibility,BaselineQualities}.cs`, `PresetProcessor.cs`, `PresetJson.cs`, `PresetExportFormat.cs`, `DataCache.LoadAllData` | `foreskin-data::load` | done |
| `DataCaching/Loading/{DataCachePostLoadProcessor,ItemAvailabilityFixpoint}.cs` | `foreskin-data::load::post` | done |
| Enabled-object logic of `Forms/{SettingsForm,SciencePacksLoadForm,SavefileLoadForm,EnabledObjectsIconIndex}.cs`, `MainForm.SettingsButton_Click`, `ProductionGraphViewer.ApplySaveUi` | `foreskin-data::enabled` | done |
| `Models/ProductionGraph.cs`, `Models/Nodes/{BaseNode,SupplierNode,ConsumerNode,PassthroughNode,NodeLink,ItemQualityNodeState,ItemQualityNodeMessages}.cs`, `QualityPairs.cs`, `LinkChecker.cs` | `foreskin-graph::{graph,nodes,links,quality}` | done (`UpdateNodeValues` is the solver, `InsertNodesFrom*` the saves; events are left to the session) |
| `Models/Nodes/{RecipeNode*,SpoilNode,PlantNode}.cs`, `Models/*Selector.cs`, `ProductionGraph.UpdateNodeMaxQualities`, creation and the set/auto-set parts of `RecipeNodeController`, `SpoilNodeController`, `PlantNodeController` | `foreskin-graph::{nodes::{recipe,spoil,plant},selectors,graph}` | done (the recipe controller's module add/remove helpers and the other recipe error/warning resolutions are in `foreskin-graph::session`) |
| `Models/Solver/*` (OR-Tools GLOP), `ProductionGraph.UpdateNodeValues` | `foreskin-graph::solver` (good_lp + HiGHS): `ProductionSolver` + `LpModel` (`GoogleSolver`, with the `Display` dump), `Graph::{optimize, update_node_values}` (pause flag respected there) | done (a component without optimal solution gets all zeros, is logged and comes back as a `SolveError`; the graph's power settings are base 10 exponents, see "Deviations from C#" for their defaults) |
| `ProductionGraphView/{Annotations/*,ProductionGraphViewer.Annotations.cs,Elements/*Annotation*}` | `foreskin-graph::annotations` (layer, hit testing and resizing, text and shape sizing and defaults, clipboard, export bounds), `foreskin-app::canvas::annotations` (drawing, mouse handling) | done (the full graph image itself is `ImageExportForm`) |
| `Forms/{TextPropertiesForm,ShapePropertiesForm}*` | `foreskin-app::annotations` | done (`FontDialog` is a size input and style check boxes: the font family is kept from the file or the settings, not chosen, and all text is drawn in egui's font) |
| `Serialization/*` (`.fjson` v7/v8), `ProductionGraphViewer.{ApplySaveUi,ImportNodesFromDocument}`, `ProductionGraphView/NodeCopyOptions.cs` | `foreskin-graph::save` | done (grid alignment of imported nodes and the preset choice on load are left to the app) |
| `Graph/*` (session, editor, autoconnect, view models), clipboard / align / add-node / selection logic of `ProductionGraphViewer` and `Elements/*`, `GridManager.AlignToGrid`, recipe module commands and fixes | `foreskin-graph::session` | done (view models are on-demand snapshots, events come from `Session::take_events`, node ids carry no epoch: `Session::epoch` changes on clear, no attach/detach) |
| `ProductionGraphView/*` (canvas, elements, links, grid, annotations), `Controls/GraphicsStuff.cs` | `foreskin-app::canvas` | done (view, grid, selection, moving, delete, node frame, tabs, links, supplier/consumer/passthrough/spoil/plant nodes, recipe nodes (`canvas/recipe`) with level of detail, simple and icon views, link dragging and context menus (`canvas/interact`), clipboard, autoconnect, tooltips and the selection summary (`canvas/tooltips`), `PointingArrowRenderer` (`canvas/guide_arrows`), annotations (`canvas/annotations`)) |
| `Forms/MainForm*` (top bar, file flows), `UserMessages.cs`, `DataReloadForm*`, `DataCaching/ErrorLogging.cs`, `AppVersion.cs`, `Program.cs` | `foreskin-app::{main_window,document,loading,messages,logging,paths,icons}` | wip (missing M1, M2; Export Image opens `export::ExportWindow`; Show Graph Summary opens `summary::SummaryWindow`; Settings opens `settings::SettingsWindow`, a preset change goes through `Pending::Reload`) |
| `Controls/IRChooserPanel*`, `ChooserIconGrid`, `ChooserLayout`, `RecipeToolTip`, `ProductionGraphViewer.{AddItem,AddNewNode}`, `EditPanelScreenLayout.GetChooserTopLeft` | `foreskin-app::chooser` | done (`RecipePanel` is not part of the chooser; the card is `canvas::tooltips::recipe_card`) |
| `Controls/EditRecipePanel*`, `EditFlowPanel*`, `ProductionGraphViewer.{EditNode,EditRecipeNode}`, `EditPanelScreenLayout`, `EditPanelViewportLayout` | `foreskin-app::editors` | done |
| `Forms/SettingsForm*`, `SciencePacksLoadForm`, `SavefileLoadForm` | `foreskin-app::settings::{options,window,presets_tab,enabled_tab,graph_tab,science}` | wip (presets, enabled objects with science pack selection and graph options are done. Import new preset and load enabled objects from a save file open `presets::{import,savefile}`; compare presets opens `presets::compare`. Missing M4-M8, M12) |
| `DataCaching/{FactorioPathsProcessor,FactorioInstallValidator,Factorio*Helper,FactorioBenchmarkRunner,IconCacheProcessor}.cs`, logic of `Forms/{PresetImportForm,SavefileLoadForm}.cs`, `Mods/*` (Lua in `assets/mods`) | `foreskin-data::import` | done |
| `Forms/PresetImportForm*` (dialog), `SavefileLoadForm*` (dialog), `DataReloadForm` (import progress) | `foreskin-app::presets::{import,savefile}` | done (name rules and checks, progress and cancel, overwrite and missing-icons questions) |
| `PresetSelectionForm*`, `ProductionGraphViewer.ResolveChosenPresetAsync` | `foreskin-app::presets::select`, `main_window::preset_choice` | done (opening a graph compares the presets on a thread: the graph's own preset if it matches, else the selection window; `Reload` and `New` skip it) |
| `Forms/PresetComparatorForm*` | `foreskin-data::compare` (diff, row colors, filters), `foreskin-app::presets::compare` (window) | done (new Qualities tab; the window is opened from the Presets tab of Settings with 2+ presets. Not ported: icons in the lists, the recipe tooltip drawing (a plain text hover shows both sides), the preset lists are the valid presets rather than `.pjson` + `.dat` files) |
| `Forms/GraphSummaryForm*` | `foreskin-graph::summary` (tables, rows, sorting, filters, CSV text; `summarize`), `foreskin-app::summary` (window) | done (buildings, items/fluids and key nodes tabs with the C# columns, texts, sorting and filters; "Export CSV" is "Copy as text" and copies the same CSV to the clipboard; the lists are `egui::Grid`s since `egui_extras` is not a dependency) |
| `Forms/ImageExportForm*`, the `FullGraph` mode of `ProductionGraphViewer.Paint` | `foreskin-app::export` (form, offscreen render, see "Image export"), `canvas::graph` (drawing shared with the canvas) | done |
| `Properties/Settings*`, `Settings.cs` | `foreskin-app::settings::store` | done |

## Parity audit

Every form, control, menu, shortcut and README section of Foreman, marked `ported` or
`missing`. "Deviations from C#" below lists ported items that behave differently on purpose.

### Missing

| # | C# | Missing in Foreskin |
|---|---|---|
| M1 | `DataReloadForm` close | the "Preset load interrupted" warning when closing during a load |
| M2 | `DataReloadForm`, `CustomProgressBar` | the "Preparing Foreman: x" title and the "(n%) text" drawn in the bar (a "Loading preset" window with a bar and status line instead) |
| M3 | `GraphSummaryForm` "Export CSV" (3 buttons) | saving a CSV file ("Copy as text" puts the same CSV on the clipboard) |
| M4 | `SettingsForm` preset "Delete" and "Confirm Delete" | deleting presets |
| M5 | `SettingsForm` `PresetMenuStrip` | the right click menu on the preset list (selecting is ported as buttons and double click) |
| M6 | `SettingsForm.ListView_KeyDown` | Ctrl+A in the enabled object lists |
| M7 | `SettingsForm` list click handlers | multi-select, and click or double click toggling all selected rows |
| M8 | `SettingsForm` recipe list hover | the recipe tooltip in the enabled "Recipes" list |
| M9 | `PresetComparatorForm` | icons in the lists and the drawn recipe tooltip (plain text hover instead) |
| M10 | `TextPropertiesForm` `FontDialog` | choosing a font family (size and style are ported) |
| M11 | `IconCache.CombineIcons` | combined boiler and generator recipe icons (only the first icon is drawn) |
| M12 | "Enable Dark Mode" | applying it beyond the graph canvas |
| M13 | `IRChooserPanel` focus leave | closing the chooser when focus leaves it (a click outside or Escape closes it) |

### Main window (`MainForm`)

| Control / shortcut | Status |
|---|---|
| New Graph, Load, Save, Save As, Import Graph | ported |
| Add Item, Add Recipe, Autoconnect, Settings, Export Image, Help / Git repo | ported |
| Show Gridlines, Minor / Major Gridlines, Align Selected | ported |
| Base Time, Icon View, Pause all calculations, Show Graph Summary, version label | ported |
| Ctrl+S save, Space toggle gridlines | ported |
| Unsaved changes prompt on close / new / load, maximized start | ported |

### Dialogs

| Form: controls | Status |
|---|---|
| `DataReloadForm`: loading window with progress | ported |
| `DataReloadForm`: interrupted warning, title, bar text | missing (M1, M2) |
| `GraphSummaryForm`: Buildings (Assemblers, Miners, Power, Beacons), Items/Fluids and Key Nodes tabs, filters, check boxes, column sorting, building / beacon / power totals, Net Power, Close | ported |
| `GraphSummaryForm`: "Export CSV" to a file | missing (M3) |
| Node menu "Summarize node" / "Summarize selection" (new, no Foreman 2.0 counterpart): `foreskin-graph::summary::selection`, `foreskin-app::summary::selection`. Shopping list of the recipe nodes: machines, modules, beacons (machines x "# Beacons", nothing shared) and beacon modules, plus power from `recipe_totals`. Counts follow the round assembler count setting | added |
| `ImageExportForm`: path and Browse, Scale, Transparent Background, Limit to View, Image Size, Export, messages | ported |
| `PresetImportForm`: Factorio location and Browse, mod folder and Browse, preset name (rules), notes, Import, Cancel, progress, overwrite and missing icon prompts | ported |
| `PresetSelectionForm`: columns, compatibility, hover details, double click, load / don't load buttons | ported |
| `PresetComparatorForm`: preset drop-downs, Read / Select, tabs, Hide Equal / Similar, Show Unavailables, Filter, three synced lists, Close | ported |
| `PresetComparatorForm`: list icons, recipe tooltip | missing (M9) |
| `SavefileLoadForm`: save file dialog, wait and Cancel, mod mismatch prompt, errors | ported |
| `SciencePacksLoadForm`: pack buttons, prerequisite toggling, Confirm, Cancel | ported |
| `SettingsForm` Presets tab: current preset, list, use (button, double click), Import New Preset, Compare Presets, mods and difficulty, switch prompt | ported |
| `SettingsForm` Presets tab: Delete, context menu | missing (M4, M5) |
| `SettingsForm` Enabled Objects tab: seven lists, Filter, Show Unavailables, check boxes, Enable All, Assign based on science packs, Load from save | ported |
| `SettingsForm` Enabled Objects tab: Ctrl+A, multi-select toggling, recipe tooltip | missing (M6, M7, M8) |
| `SettingsForm` Graph Options tab: quality steps, level of detail, simple view limit, icon size, link arrows and width, science abbreviation, recipe tooltip, rounding, editor lock, over/under flags, guide arrows, defaults (assemblers, modules, direction, smart direction, simple passthrough), advanced and solver options | ported |
| `SettingsForm` "Enable Dark Mode" check box | ported |
| `SettingsForm` dark mode outside the canvas | missing (M12) |
| `SettingsForm` Confirm, Cancel | ported |
| `TextPropertiesForm`: text, alignment, text and background color, transparent, size and style, preview, OK, Cancel | ported |
| `TextPropertiesForm`: font family | missing (M10) |
| `ShapePropertiesForm`: type, fill color, No fill, opacity, border color and width, OK, Cancel | ported |

### Canvas (`ProductionGraphViewer`, `Elements/*`)

| Interaction | Status |
|---|---|
| Ctrl+C, Ctrl+X, Ctrl+V; Delete (confirm over 10 nodes) | ported |
| Arrow keys move (Shift: major grid); W/A/S/D pan (Shift: x5); Escape cancels Add Shape | ported; W/A/S/D differ on purpose: Foreman pans 10 pixels per key event (so at the OS repeat delay and rate), Foreskin slides the view while a key is held, 800 screen points a second (4000 with Shift) from the first frame, like the map view; not with Ctrl/Command or Alt, while a widget has focus or after the window loses it. The dirty mark and the undo step are taken when the pan ends |
| Shift locks a drag to one axis | ported |
| Middle / right drag pans, wheel zooms about the cursor | ported |
| Left click node (editor), left click warning sign (auto resolve), double click annotation | ported |
| Rubber band selection; Ctrl adds / toggles, Alt removes | ported |
| Drag from item tab to link; Ctrl drop makes a passthrough; Ctrl drag over passthroughs makes a bus; right click cancels | ported |
| Add shape by dragging; annotation move, resize, cursors | ported |
| Background menu: Add Item, Add Recipe, Add Text, Add Shape | ported |
| Node menu: delete, flip, clear selection, auto-connect inputs / outputs, copy / paste key node status, passthrough simple draw | ported |
| Recipe node menu: default assemblers / modules, remove modules / beacons, copy options, checkable paste options | ported |
| Item tab menu (Delete connections), warning sign menu (fixes), annotation menu (Properties, Delete) | ported |
| Node, tab, warning, assembler, beacon and module tooltips; top left hints; selection summary; recipe card | ported |
| Grid, guide arrows, link arrows and dynamic width, level of detail, simple and icon views | ported |

### Chooser and editors (`Controls/*`)

| Control / interaction | Status |
|---|---|
| Chooser: groups, scroll, filter, Recipe Only, Ignore Assembler, Show Disabled, Ingredient / Product / Fuel, quality, saved flags | ported |
| Chooser: click picks (Shift keeps open), right click toggles a recipe, source / passthrough / output / spoil / plant buttons, tooltips, click outside closes | ported |
| Chooser: close on focus leave | missing (M13) |
| `EditRecipePanel`: quality, assembler, fuel, Auto / Fixed, modules (right click fills / removes all), beacons and counts, neighbours, extra productivity, Key Node and title, Low Priority, tooltips | ported |
| `EditFlowPanel`: Auto / Fixed, value, simple throughput node, Key Node, title | ported |
| `RecipePanel` (card next to the editor), `RecipeToolTip` | ported |
| `SyncListView` (comparator lists scroll together) | ported |
| `DataObjectCheckedListBox` (unused by any C# form) | ported (nothing to port) |

### Foreman README sections

| Section | Status |
|---|---|
| Download, Releases | ported (release zips, README "Install") |
| Usage: first nodes, dragging, passthrough bus, panning, selection, moving, clipboard, hints | ported |
| Menu: add buttons, gridlines, time unit, summary, pause, save / load / import, clear (New Graph) | ported |
| Item / Recipe Selection (1) to (5) | ported |
| Nodes: four kinds, tab and border colors, flags, simple passthrough, warning sign, menus, editors | ported |
| Recipe Node Options: assembler, modules, beacons, fuel, fixed count, neighbours, beacon values | ported |
| Settings: Presets (import, compare) | ported; delete missing (M4); import has no difficulty choice |
| Settings: Enabled Objects (manual, save file, science packs, unavailable, right click in chooser) | ported |
| Settings: Graph Options (all entries) | ported |
| Exporting the graph | ported |
| Major changes from Foreman 1.0 | ported (features described above) |
| Troubleshooting, Contributing | nothing to port (Windows runtime and Foreman project notes) |

## Image export

The image is drawn by the canvas's own code (`canvas::graph::paint_full`) into egui shapes of
a headless `egui::Context`, tessellated, and rasterized on the CPU (`export::raster`:
premultiplied alpha, bilinear textures, anti-aliasing from egui's feathering). The context is
new for each export, so all the textures it uses (font atlas and icons) come back in its
output. This needs no GPU or window (the tests run headless), no extra dependency and no tie
to eframe's backend, and the image size is not limited by a maximum texture size; a wgpu or
glow read-back would be. The price is that large images take a while on the UI thread, and
images over 2 GiB are refused with the save error.

As in C# the image has the print style (regular nodes whatever the zoom or icon view, no
passthrough circles), the chosen level of detail and no grid, selection, tooltips or arrows
to off screen nodes. The background is the canvas's.

## Known C# quirks

Ported as-is.

- "Limit to View" applies the chosen scale before the view offset and the half view size,
  which are not scaled, so at scales other than the view's the image is shifted.

- The preset comparer's module hover text has no line break between the pollution and quality
  lines, its module comparison tests the speed bonus twice and never the pollution bonus, and
  machines (assemblers, miners, power) are always "alike inside" so only their names color them.
  Two zero crafting times or zero amounts divide to NaN in C# and never match; Rust treats equal
  values as matching so a preset compared with itself is empty.

- `RecipeShort.Equals(IRecipe)` returns true when name or ingredient/product count differ; only
  same-shaped recipes are compared in detail.
- `PlantNaInPrComparer` compares seeds by reference, so processes with seeds never match across
  two caches.
- `Clear()` does not list the energy and rocket launch subgroups by name again, and keeps
  `QualityMaxChainLength`.
- With no preset loaded, importing a level 0 quality maps it to the error quality.
- Temperature range names with both bounds infinite read `Name(any°)` (no space).
- An offshore pump whose filtered fluid has no extraction recipe yet creates it but is not
  linked to it (later pumps with the same filter are).
- `TestPreset` does not clamp generator temperatures like the full load does, so its generator
  recipe names can differ from the loaded ones.
- A resource product without an `amount` is added with amount 0.
- Post-load drops the heat and burner generator recipes when the preset has no machine for them.
- The science pack order uses a comparer that is not a total order (tier, plus or minus 1000 for
  prerequisites); .NET's sort is reproduced (`load/post/net_sort.rs`).
- Enabling from science packs or a save file never adds qualities, so confirming the settings
  afterwards disables every quality but the default one.
- Enabling from science packs treats a pack obtainable through either of two research branches
  as needing what both branches share, and selecting packs follows only those prerequisites.
- Enabling from a save file uses the save's recipe flags and ignores its technologies.
- A typed install location that is the executable's folder, without a trailing separator, is
  resolved one level too high and refused.
- The default scale of an icon is `default size / icon size` in integers, so sizes that do not
  divide it draw at the wrong size.
- The divisor of an icon's average color starts at 1.
- The save mod mismatch message prints a literal `{0}`.
- A name listed twice in a save export fails the read.
- Reading a save leaves the `foremansavereader` entry in `mod-list.json`.
- A supplier, consumer or passthrough node with invalid links only offers "Delete node": the
  invalid link flag is one of its errors, so "Delete invalid links" is never reached.
- The quality "doesnt exist in preset" error of suppliers and consumers follows the quality's
  availability, so the "isnt available in regular gameplay" warning is never set.
- A recipe node's beacon module with a missing quality sets the assembler module flag
  (`AModuleQualityIsMissing`); `BModuleQualityIsMissing` is never set.
- The "Efficiency" and "Efficiency Only" module styles return one module, not a full set: the
  permutations share one array, so the chosen one reads its final state, the last efficiency
  module in slot 0 (`selectors/module.rs`).
- `RecipeNode.Fuel` only forgets a burnt item set by hand when the fuel itself changes, so
  "Update burn result" (set the same fuel again) changes nothing.
- The quality multiplier of a product's first step is multiplied by the recipe quality's
  `next_probability` as well (a chance of 1 for normal quality is what keeps it intact).
- `GetAssemblerPollutionProduction` and `GetBeaconPollutionProduction` always return 0, and a
  beacon's power is its energy production plus drain.
- The solver names a link variable with the consumer's node id for both `S(...)` and `C(...)`
  (only visible in the model dump).
- Autoconnect does not check fluid temperatures, so it can make invalid links.
- Pasting node options skips a module list entirely if any of its modules does not fit.
- A save lists the recipe's quality where the beacon's belongs, so a beacon of a quality used
  nowhere else is dropped, with its modules, when the file is loaded.
- The axis a Shift drag is locked to is taken when Shift changes: with Shift already held
  before the press, it is that of the last node pressed then, or of graph (0, 0).
- With dynamic link width, links of Foreman's own "§§" fluids count towards the item maximum
  but are scaled by the fluid maximum.
- A click without modifiers does not select a node (it opens the node's editor).
- Opening the flow editor of an auto node stores the value shown as the one set.
- The recipe editor's beacon inputs keep their values when the beacon is removed, and the next
  beacon picked takes them; opening it caps a node's beacon values at 1000.
- A chooser whose selected group is empty moves to the leftmost non-empty group before it, not
  the nearest, else to the rightmost one after it.

- A graph with only annotations is thrown away without asking while it has no file, and
  annotations do not count towards the bounds the view is held to.

- The summary's Key Nodes filter has no check box for spoil and plant nodes, so those key nodes
  are never listed. Its beacon power is the quality-scaled consumption plus drain, not the
  recipe node's energy production.

## Deviations from C#

Only where C# crashes, keeps dangling references, writes files its own reader rejects, differs
in FOIC error reporting and PNG handling, or where preset import has to differ for Linux and
without GDI+.

- `Graph::new` has `pull_output_nodes_power` 1 and `low_priority_power` 2, what
  `MainForm.NewGraph` sets, not the `ProductionGraph` constructor's 10 and 1e5: the solver uses
  `10^power`, and `10^1e5` is infinite. Do not change them back.
- `Graph::create_link` and the delete methods return `GraphError` where C# asserts and carries on.
- Saves keep a consumer node's `DesiredRate` (written by earlier Foreman releases, ignored on
  load) and write it for manual consumers; the current C# writer drops it.
- Saved recipes and plant processes are listed in order of first use (C# `HashSet` order); saved
  files end lines with `\n` on Windows too.
- A save that cannot be loaded returns `LoadError` after removing the nodes added so far.
- Connected components and their nodes are listed oldest first (C# follows `HashSet` order).
- A recipe node's inputs and outputs are rebuilt when it is edited through `Graph::edit_recipe`,
  not on first read after a change (C# `ioUpdateRequired`); the fuel temperature a burner sees is
  stored with the node and refreshed whenever its state is.
- Creating a recipe node for a recipe without assemblers, or without a default assembler
  quality, creating a spoil node for an item that does not spoil and a plant node for a
  process without seed return `GraphError` (C# throws).
- The missing-quality message of a recipe node names a beacon module's quality when the
  assembler modules have none (C# throws on `First`).
- The average temperature of a generator's input ends at a loop of passthrough nodes (C#
  overflows the stack).
- `Clear()` also resets the helper objects' links to dropped data.
- Beacon effectivity at 999 or more beacons returns the capped value (C# indexes past the profile).
- A module without an item of its name is unavailable (C# throws).
- Deliberate divergence: in the recipe editor, when "# Beacons" goes from 0 to above 0 while
  "/Assembler" is 0, "/Assembler" is set to 1 once (Foreman 2.0 leaves it 0). Nothing else
  changes it; a template pick still ends with the template's own value. The three beacon number
  labels also show hover descriptions.
- Deliberate divergence: for a beacon whose profile gives 0 at 2 beacons and above 0 at 1
  (`BeaconData::one_per_machine`, e.g. Space Exploration beacons), the recipe editor shows
  "Machines/Beacon:" instead of "/Assembler:". It shows `1 / beacons_per_assembler` (0 if that is
  0) and stores `1 / value` (0 for 0). Only `beacons_per_assembler` is saved, so the file format
  is unchanged. Stacking beacons keep "/Assembler:".
- Deliberate divergence: extraction recipes take beacon modules, so pumpjacks and mining drills
  offer beacons as in the game (Foreman 2.0 gives these recipes assembler modules only). A
  machine that accepts no module effects (burner mining drill) offers no beacons.
- Importing a recipe or plant process naming an item that was never imported returns
  `ImportError` before anything is created.
- FOIC write truncates an existing file. C# opens with `FileMode.OpenOrCreate`, so rewriting a
  longer cache leaves trailing bytes that its own reader rejects.
- FOIC read reports a short file as `Truncated`; C# uses the "length does not match header" error.
  C#'s "compressed payload size mismatch" check depends on its stream buffering and has no
  counterpart.
- FOIC PNGs are kept as stored: not decoded on read (C# fails the load on an invalid PNG) and not
  re-encoded on write.
- Preset exports may be zstd compressed (`.pjson.zst`); the plain `.pjson` wins.
- Boiler and generator recipe icons are described (`Icon::Combined`) rather than drawn at load;
  the app composes them.
- An unreadable icon cache is reported in `DataCache::icon_cache_error` for the app to show.
- `TestPreset` and the loader report exports C# would throw on (unknown references, duplicate
  names) as `LoadError::Invalid`.
- A science pack that needs itself ends the prerequisite search (C# overflows the stack).
- The barrel recycling filter does nothing in a preset without a `barrel` item (C# throws).
- A preset without a `rocket-silo` disables the rocket assembler (C#'s lookup by name may throw).
- Rocket launch recipes are made per launchable item and per rocket silo (`load/rockets.rs`),
  not only for `rocket-silo` with 100 `rocket-part`. The foremanexport 2.0.0 mod now writes
  `rocket_parts_required` and `fixed_recipe` for `rocket-silo` entities; a silo's part item is the
  single item product of its fixed recipe (else `rocket-part`) and the parts per launch are
  `rocket_parts_required` (else 100). `rocket-silo` keeps `§§r:rl:launch-<item>` and
  `§§a:rocket-assembler`; any other buildable silo (non-empty `items_to_place_this`) gets
  `§§r:rl:launch-<item>:<silo>` and `§§a:rocket-assembler:<silo>`, which follows the silo's enabled
  state. Older exports without the fields only get such recipes for silos that craft `rocket-part`.
  A fixed recipe without unlock technology (SE's `se-space-probe-rocket-deploy`) gets the unlocks
  of the recipes making the silo's placing items, as it runs once the silo is built; the launch
  recipes copy them from it.
- When post-load removes packs from a prerequisite set and adds others, equally ranked science
  packs of a technology may be ordered differently (.NET `HashSet` reuses freed slots).
- Settings lists order friendly names by lowercase code points, not by the current culture.
- `EnabledSet::from_researched_technologies` has no C# counterpart: it enables what the listed
  technologies and the starting technology unlock, then buildings and modules as the science
  pack dialog does.
- Every session command that can change rates recalculates, including those after which C#
  waits for the edit panel to close.
- Burning the chooser's item in a new recipe node returns `GraphError` if no assembler of the
  recipe burns it (C# throws).
- Import also searches the Linux Steam directories and `~/.factorio` for installs, every library in
  Steam's `config/libraryfolders.vdf` (and `steamapps`/`Steamapps` copies), and on Linux each drive
  under `/mnt`, `/media`, `/run/media/$USER` for `SteamLibrary` or a root `steamapps`; the
  `Factorio` folder name is matched case-insensitively.
- UI text names the app Foreskin where C# says Foreman (references to old Foreman releases stay).
- On NixOS, Factorio outside `/nix/store` runs through `steam-run` (FHS env): Steam's
  launcher is a `#!/bin/bash` script and the binary needs a generic dynamic loader.
- The Factorio version is read from `data/base/info.json` (C#: the executable's version
  resource).
- Export sections are cut with `\n` or `\r\n` line endings.
- Icon scaling (bicubic) and alpha premultiplication replace GDI+, so scaled pixels may differ
  slightly; blending, average color and border use Foreman's arithmetic.
- Tint components out of byte range are clamped (C# throws); layers with a draw size of 0 or
  less, or above 4096, are skipped.
- Image paths in mod folders are matched ignoring case on Linux too.
- A leftover `temp-save.zip` is removed before the create run; the export mod, its
  `mod-list.json` entry and the save are removed however the import ends.
- The preset files are written only after the icons are done and confirmed, so an import that is
  cancelled, declined or fails before then leaves an existing preset as it was (C# writes the data
  files first).
- Factorio runs in a writable work directory, with absolute install and mods paths.
- "Yes" in the modified graph prompt saves (C# compares the result with `OK`, so it never saves);
  if that save fails, the graph is kept.
- The window title is "Foreskin - <file name>[*]" (C#: "Foreman 2 (<preset>) - <path>").
- "Help / Git repo" opens the Foreskin repository.
- File dialogs start in the folder of `LastSaveFileLocation`, else `<data dir>/Saved Graphs`, and
  only list `.fjson` (no old `.json` files).
- "Export Image" starts in `<data dir>/Exported Graphs` (C#: next to the executable).
- The top bar is always dark, whatever `FlagDarkMode` says.
- The log is `<data dir>/foreskin.log`, with UTC times.
- Gridline settings out of the dropdown's range are clamped (C# throws).
- The canvas uses egui's fonts at the C# point sizes (96 dpi); bold titles are drawn twice, and
  link ends and arrow caps are drawn as circles and triangles.
- A selection box started on an unselected annotation starts where the button was pressed
  (C# starts it where the last one did).
- Graph units are pixels at 96 dpi, so text boxes of files saved at another DPI are scaled
  on load and saved as 96. Label text is measured and drawn with egui's font, so fitted boxes
  differ somewhat from GDI+'s.
- The grid settings stay in the app settings, as in C#: a graph file only holds the view offset
  and scale.
- Smooth (touchpad) scrolling zooms one step per 50 pixels.
- A context menu opens a frame after the right click: the clipboard text is asked for first.
- Ctrl+C and Ctrl+X follow the toolkit's copy and cut events.
- Escape closes a chooser too. Its check boxes are saved when changed, not when it closes.
- The chooser is laid out by egui from fixed control widths; the group icons of disabled groups
  are faded, not greyed.
- The recipe tooltip's title and item names are one line each, shrunk to fit (C# wraps them).
- The node editors are laid out by egui, numbers are drag inputs, and Escape closes them. The
  neighbour and extra productivity inputs follow the selected assembler (C# only ever hides
  them while the panel is open).
- The import window has no difficulty choice (Factorio 2.0 has none); the Factorio location
  list is a "Detected" drop-down next to the text box. The import work folder is `<data dir>/work`.
- Cancelling an import waits for Factorio to be killed and the cleanup to finish, then closes.
- C# quirk, ported: the selection list's Mods (%) column ignores that added mods are not
  required mods, so it goes negative when the preset has more mods than the graph (vanilla
  graph vs Space Age shows "-%200").
- The preset selection list shows "NaN" for a share with nothing required (C# divides by zero).
- The summary window lists numbers with a comma as thousands separator and a dot as decimal
  point (C# follows the current culture) and orders names by code points.
- With no preset loaded or no valid preset at all, opening a graph goes straight to the load,
  which reports the missing default preset.

## Foreskin-only features

Not in Foreman 2.0: there is no C# reference.

| Feature | Where |
|---|---|
| Graph undo/redo (Ctrl+Z, Ctrl+Shift+Z on the graph canvas, not while a text field has focus or an editor/chooser/modal is open; no Ctrl+Y, no menu entry). Foreman has none. A step is any change of nodes, links or annotations seen at the end of a frame with clicks, keys, text or paste (menu actions, paste, delete, links, editor edits, annotation add/delete/properties); a drag on a widget, typing in a text field and an open annotation properties window are each one step, taken when the button is released, the focus leaves or the window closes (Cancel leaves none); settings and the rate unit/pause toggles become the new baseline instead of a step. Moves are not steps: snapshots are compared without locations, and undo/redo keep the current location of nodes and annotations that exist before and after (a node that comes back takes the location it last had). Up to 100 steps, snapshots of `Graph` and `AnnotationLayer` (`graph_history.rs`, over the `History<T>` shared with the map builder, `history.rs`). `Session::restore_graph` (`Graph::restore_nodes`) puts nodes and links back, keeps settings, recalculates and raises the usual events; the dirty mark is refreshed (undo to the saved state drops the `*`); vanished ids leave the canvas selection; undo is unavailable while an editor is open (the canvas is disabled then), so there is no editor to close. Resizing an annotation is one step and undo restores its old geometry whole. History is cleared by New, Open and preset reload (`Document::new`/`restored`). Settings, enabled objects and view pan/zoom are not undone | `crates/foreskin-app/src/graph_history.rs`, `history.rs`, `document.rs`, `canvas/mod.rs`, `main_window/mod.rs`, `crates/foreskin-graph/src/session/mod.rs`, `graph/edit.rs`, `annotations/mod.rs` |
| Planning map: loading the charted world of a save (all of the player force's entities, resources, cliffs and tiles) into a cached snapshot | `crates/foreskin-map`, `assets/mods/foreskinmap_1.0.0` |
| Planning map sprites: entity sprite definitions exported at data stage, frame 0 cut from the user's install and mod zips into a cache per mod set; belt corner/cap and pipe shapes chosen from the neighbours. Assumption: the belt corner rows of `animation_set` are not in the 2.0 docs and are taken as `east_to_north` 5, `north_to_east` 6, `west_to_north` 7, `north_to_west` 8, `south_to_east` 9, `east_to_south` 10, `south_to_west` 11, `west_to_south` 12 (`*_index` fields override). Assumption: start/end caps are drawn on the tile behind/ahead of the belt | `crates/foreskin-map/src/sprites`, `assets/mods/foreskinmap_1.0.0/instrument-after-data.lua` |
| Map view: "Map"/"Graph" button at the right end of the top bar (outside Foreman's button grid); load or refresh a save in the background, surface list with Space Exploration zones grouped under their planet, pan (middle drag, or W/A/S/D held at 800 screen points a second at any zoom; right drag removes planned entities; Alt+D takes the deconstruction planner) and zoom, tiles in map colours, sprites from 8 points a tile (map-colour boxes below), hover tooltip. The last save is the `LastMapSave` setting. Actions on the graph (New, Load, Import, Add Item/Recipe, Autoconnect, Align) switch back to the graph | `crates/foreskin-map/src/view`, `crates/foreskin-app/src/map`, `main_window/map_view.rs` |
| Map plan layer: "Build" side panel, place/select tools, move, rotate (R, about the footprint centre; a 2x1 turns about its top left tile), delete (Delete, or right click on a planned entity with any tool in hand; holding the right button and dragging removes everything the pointer passes over, sampled every 0.5 tile so fast moves skip none, as one undo step; built entities, ports and links are never removed; right click on empty ground puts the tool down or opens a link's menu; deconstruction planner: Alt+D or the "Deconstruction planner" button at the top of the Build panel puts it in hand, a left drag draws a red box (planned entities it reaches are tinted red) and on release removes them as one undo step, a click removes the one under the pointer, Q/Esc/right click on empty ground/Alt+D again put it down, `map/plan/decon.rs`), undo/redo (Ctrl+Z; Ctrl+Y or Ctrl+Shift+Z; up to 100 builder edits as plan snapshots in `map/plan/history.rs`, cleared when the plan changes from outside the builder or the document changes), copy/cut/paste (Ctrl+C/X/V put the copy in hand like a Factorio blueprint, as text on the system clipboard too: ghost with its centre on the pointer, red when blocked, each click places all of it or none, R/Shift+R turn and F/G flip it, the Build panel's "Save as template" (name field, default "Blueprint", Save) writes the copy as turned/flipped as a non-repeating template via `Library::save` (built by `template::session::build_template`, shared with the editor), `map/plan/paste_tool.rs`, transforms in `foreskin-map` `plan/clipboard.rs`; G is the block gap again once the copy is put down), recipe of planned machines via the recipe chooser limited to what the machine crafts, plan drawn light blue over built entities, plan saved in `<graph>.fmap`. Assumptions: refused are overlaps with built collision boxes (resources, ghosts and robots do not block, cliffs do), with planned entities, on uncharted tiles, on tiles named `*water*` or `se-space`; only offshore pumps may overlap water; on SE space surfaces (zones other than planet/moon) the water/`se-space` check is skipped because floor is laid under what is built. Entities of type resource, cliff, ghost, robot are not offered in the build list. `.fmap` is written on every graph save; a plan made on another save asks "Keep the plan on <save>?" when a map is loaded | `crates/foreskin-map/src/plan`, `crates/foreskin-app/src/map/plan`, `document.rs`, `main_window/map_view.rs` |
| Blocks on the map plan: planned machines of one kind with one recipe grouped into a block (Ctrl+G, Ctrl+Shift+G or the panel buttons; refused with "A block needs machines of one kind with one recipe"), ports from the recipe (one per ingredient and product, default inputs on the west edge and outputs on the east edge of a ring of tiles around the members, Shift-drag moves one along the ring), abstract links between ports (drag from a port to a port of another block carrying the same item, or to the ground for a sink/source marker; rate = smaller of what the output makes and the input wants, a shared port splits evenly; stored as `blocks` and `links` of each surface in `.fmap`, the `.fjson` is untouched). Both ways to the graph: "Create graph node" adds a recipe node with the block's machine and as many buildings as members (rate type manual); "Place on map" in a recipe node's menu puts `ceil(machines)` machines down as a linked block (+/- columns, G gap), a linked block shows "needs X, placed Y" when the counts differ and takes its port rates from the node; deleting the node unlinks the block. Assumptions: unlinked block rates are recipe amounts times crafts per second of one machine (speed over time) times members, without modules, beacons or productivity; the graph node id is stored as a plain number; a node of 6.0000001 machines counts as 6 | `crates/foreskin-map/src/plan/block`, `crates/foreskin-app/src/map/graph_link.rs`, `crates/foreskin-app/src/map/plan/blocks.rs`, `paint_blocks.rs`, `canvas/interact/menu.rs` |
| Belts on the map plan: belt tool (pick a transport belt of a tier in the Build panel, labelled "Transport belt (15/s)", items per second = `belt_speed * 480`), left drag from tile to tile places a straight path or an L (first leg along the drag's dominant axis, horizontal on a tie), blocked tiles are red in the preview and skipped with "N tiles blocked", ending on a planned belt of the tier joins it; starting on an output port and ending on an input port orient the first/last belt out of/into the block and are saved as `belt_ports`; the first underground placed is the input, then the output snaps along its direction up to `max_underground_distance` tiles ("Too far: max N tiles"); splitters (2 wide) from the Build panel, with an inspector for input priority, output priority and filter (stored as the optional `settings` of a planned entity in `.fmap`, version stays 1; a filter puts the output priority on a side, `None` becomes `Left`); "Draw as belt" in the context menu of a link arms the belt tool from its source port and the link is replaced once a belt path joins both ports; the deconstruction box removes belts like any planned entity; hovering a belt highlights its line (through belts and undergrounds, stopping before splitters and side-loads, arrows every 2 tiles), also for built belts. The belt graph (`belts::BeltGraph`) is the input of the throughput numbers. Assumptions: a belt is one flow of up to both lanes at its tier's speed, lanes are not modelled and a side-load is only recorded as one; an underground input pairs with the nearest output of its tier and direction within range, an input of the same tier in between blocks it; a belt entered from the side is a curve unless it is also fed from behind or from its other side (then a side-load); the back of an underground output takes nothing; belts of other tiers are in the way, not joined | `crates/foreskin-map/src/belts`, `crates/foreskin-map/src/plan/settings.rs`, `crates/foreskin-app/src/map/plan/belt.rs`, `panel.rs`, `input.rs` |
| Belt throughput on the map plan: `flow::solve` takes the belt graph, supplies (output ports, source markers) and demands (input ports, sink markers, unlimited) and gives flow per belt per item, splitter in/out per side, delivered vs wanted per demand and backed-up per supply. Backwards each node gets what its downstream takes (belt capacity, successors, demands); a splitter shares 50/50 and a side that takes less gets its share and the rest goes to the other (15/s in, left takes 5: 5 and 10), output priority fills its side first, input priority serves its input first when the outputs take less than comes in; forwards each belt carries min(incoming, capacity, taken), all items sharing the capacity. Belt loops are not solved: "Belt loop at x, y is not supported" is drawn there and the other belts still solve (a whole connected component with a loop is left out). The map draws `flow/capacity` (up to 1 decimal) in the middle of every straight stretch, orange at capacity and red where a demand is short, `5/15` and `10/15` on the outputs of a splitter, `delivered/wanted` in red on a short input port and `+3 backed up` in orange on a supply, from 12 pixels a tile; recomputed only when the plan changes; toolbar toggle "Show throughput" (default on, not saved). Assumptions: a filter is sent to the output priority side only and every other item to the other side only, nothing overflows (the game does not document blocked filter sides); a filter without an output priority side does nothing; a side-load fills one lane of its target, at most max(0, capacity/2 - straight_in/2), each side its own lane, and the rest backs up, while a curve (side into a belt with nothing behind it) fills the whole belt, and only totals are tracked downstream; what backs up is shared by the supplies of the item in proportion to their rates; belts upstream of a splitter that takes less show what they could carry (the splitter's input numbers show what it takes); built belts are not solved yet (they carry nothing); source markers supply the rate of the port they are linked to | `crates/foreskin-map/src/flow`, `crates/foreskin-app/src/map/plan/flow_labels.rs`, `toolbar.rs` |
| Inserters on the map plan: placed from the Build panel like any 1x1 entity (R turns it); the ghost shows a green marker on the pickup tile and a red one on the drop tile, the default offsets of the prototype turned clockwise by the direction. Throughput (`foreskin_map::inserter`): arm cycle ticks = `2 * floor(0.5 / rotation_speed)` (burner 76, inserter 70, fast/bulk/stack 24, as measured on the wiki; a long-handed inserter measures 48 where this says 50, accepted), items/s = `60 / cycle_ticks * hand_size`. Hand size: settings "Inserter hand size" and "Bulk inserter hand size" (Settings window, "Map" tab, 1-255, default 1; `InserterHandSize` and `BulkInserterHandSize` in the settings file, old files get 1) and an optional override per planned inserter ("Hand size" in the Build panel, empty = the setting; stored as the optional `{"type": "inserter", "hand_size": N}` of `settings` in `.fmap`, version stays 1). In the flow (`flow::inserter_flow`) an inserter from a planned belt to a member machine of a block demands, for the recipe's ingredients the belt carries, min(its maximum, the machine's need = block input rate / member count, shared by the inserters of that machine); several ingredients are taken in the recipe's ratio; a machine to belt inserter supplies the products the same way; a port rate is reduced by the share of the members that inserters serve, so belts joined to the port directly work as before; any other inserter (machine to machine, chests, ground) only shows its maximum. Labels on planned inserters from 12 pixels a tile: `≈0.86/s` (what it moves; grey and its maximum outside a flow), red `needs 1.2/s` when the machine wants more than the maximum. Built inserters: hover tooltip line `Max ≈X/s` from the setting or their own `inserter_stack_size_override`, no flow is solved for them. Assumption: the numbers are the chest to chest rate, belt pickup and drop timing, waiting for items and inserter chaining are not modelled (hence the "≈"); belt lane choice and research bonuses read from the save are out of scope | `crates/foreskin-map/src/inserter`, `crates/foreskin-map/src/flow/inserters.rs`, `plan/settings.rs`, `crates/foreskin-app/src/map/plan/inserters.rs`, `flow_labels.rs`, `settings/map_tab.rs` |
| MCP server: `foreskin-mcp` binary speaking MCP 2025-06-18 over stdio (newline-delimited JSON-RPC 2.0, no live link to the app) so an LLM can load a preset, search items and recipes, build and edit a node graph (nodes, links, rates, assemblers, modules, beacons, fuel, fixes), solve it and save a `.fjson`; tool failures are `isError` results. Performance tools for work on the app's speed: `perf_stats` (process CPU and memory from `/proc`, timing per tool call), `perf_benchmark` (solve, node/link views, serialize, parse, dirty check, preset load), `perf_scale_graph` (copies of the graph to stress them). Choices: a node added without x/y goes one row (200) above or below the node it is connected to (right of the right-most node of a taken row), else on row 0; a preset is loaded without icons and its data is reused for the next new graph while nothing changed it | `crates/foreskin-mcp` |
| Node completion (build progress): "Mark node completed" in the node menu; completed nodes are washed out and ticked, their links faded. Saved as the node field `"Completed": true`, written only when set (Foreman ignores it, the save version is unchanged); pasted and imported nodes start unmarked | `Node::is_completed` and `Session::set_completed` in `foreskin-graph` (`save/node_wire.rs` for the field), `foreskin-app/src/canvas/completed.rs` and `canvas/interact/menu.rs` |
| Per-tab belt / inserter override: right-click an item tab (not fluids) for "Belt" and "Inserter" submenus ("Default" plus the carriers the loaded preset has) that make that tab's `xN` badge count in the chosen carrier, shown even when the global badge setting is off; the tab's badge strip is sized per tab. Saved per node as `"CarrierOverrides": [{"Side","Item","Quality","Belt"?,"Inserter"?}]` (item names), written only when a node has one (Foreman ignores it, the save version is unchanged); unknown names are kept and written back, pasted nodes keep theirs. The inserter badge of a recipe node's item tab also shows the inserters one machine needs, `x100 (5)`: tab rate / `actual_set_value` (not rounded up) counted in the same inserter kind (override, else global), ceil, min 1; none on drill outputs, plant and building-less nodes (`TabView::per_machine_rate`, nothing saved) | `Node::carrier_overrides` and `Session::set_tab_carrier` in `foreskin-graph` (`nodes/carrier.rs`, `save/node_wire.rs`), `foreskin-app/src/canvas/interact/carrier_menu.rs`, `canvas/tab.rs`, `canvas/layout.rs` (`BadgeRows`), `settings/carrier.rs` |
| Template editor (Ctrl+Z / Ctrl+Y undo and redo its edits, cleared when another template is opened or New is pressed): toolbar toggle "Templates" (needs a loaded map; the map keeps its state) swaps the map area for an editor with a "Templates" side panel (library list, New/Save/Delete, name, "Repeats" with axis and period in tiles), the map's Build panel and a tile-grid canvas. Pan, right click/drag removal and the deconstruction planner (Alt+D) work as on the map. It runs the map's `Planner`, `plan::handle`, `plan::paint` and Build panel on a scratch plan with one surface `template` and `Site { surface: "template", map: Some(snapshot) }` (no terrain, so nothing collides); block tools (group, links, ports, "Place on map") are off. Save builds a `foreskin_template::Template` from the scratch entities, normalizes it and fills the prototype facts from the loaded snapshot; a new template is saved with `Library::save`, an opened one over its own file; unsaved changes (compared with what was last saved or loaded) show `*` after the name in the list and on `Save`, and opening another template, New or closing the editor asks "Discard changes to <name>?". Library: `data_dir/templates/<slug>.ftemplate`. Entities the loaded map does not know are drawn as footprints with their name | `crates/foreskin-app/src/template`, `map/toolbar.rs`, `main_window/map_view.rs`, `paths.rs` |
| Template placed as a block: "Templates" section of the map's Build panel (not in the template editor) lists the library, read when the section opens and after the editor was in use; overlap-error templates are disabled with the error on hover. Picking one arms `Tool::PlaceTemplate`, a blueprint in hand: R/Shift+R turn it (a turn swaps the repeat axis), F/G flip it, the preview and placement use the turned parts, and it stays in hand after a placement (Q, Esc or a right click on empty ground puts it down); "Copies" (1-100, only for a repeating template) puts copy k at `k * period` along the repeat axis in one click, all or none (one collision refuses everything). Entities keep direction, recipe and settings. If all crafters share one machine and recipe they become one block named after the template (not linked to a graph node: "Create graph node" and rates work as for any block, without modules or beacons), else the status says why no block was made. Assumption: ports are empty when no preset is loaded | `crates/foreskin-app/src/map/plan/template_tool.rs`, `panel.rs`, `crates/foreskin-map/src/plan/commands.rs` |
| Beacon numbers from a template: "From template..." in the beacon section of the recipe editor opens "Segment templates", the library templates whose machine is the node's assembler (overlap-error ones disabled with the error on hover). Picking one sets `Beacon count` to the template's mean beacons reaching a machine and `Beacons / assembler` to beacons per crafter, both limited to 0-1000. The beacon is selected only if the template uses exactly one beacon type, the node offers it and it is not selected yet; otherwise a note says which to pick. "Additional" and beacon modules are untouched; nothing of the template is stored on the node or in `.fjson`. The list closes when the assembler changes | `crates/foreskin-app/src/editors/recipe/template_pick.rs`, `recipe/mod.rs`, `recipe/view.rs`, `editors/window.rs` |
| Update check (notify only): on startup, in a background thread, when the setting "Check for updates on startup" (`CheckForUpdates`, default on, Settings window "Graph Options" tab, group "Updates") is set, and on demand with the top bar button "Check for Updates" (third button of row 4). A release newer than the running version shows only as a small painted up arrow next to the version label with the tooltip "Foreskin <new tag> is available (you have <current tag>)", until the app closes; clicking it opens the "Update available" window (Open release page, Close). The startup check logs failures and shows nothing otherwise; the button shows "Foreskin vX.Y is up to date." or "Could not check for updates. See log for more details". Source: latest release of `tagptroll1/foreskin` from the GitHub REST API | `crates/foreskin-update`, `crates/foreskin-app/src/main_window/update.rs`, `top_bar.rs`, `settings/graph_tab.rs` |
| Self-update: "Update now" in the "Update available" window for the Linux tarball (also `install.sh`), the Windows zip and the Windows installer; Nix and dev builds only get the notice. Downloads the release file for the install kind, checks it against the release's `SHA256SUMS` (missing file, line or a mismatch refuses the install), swaps the install folder (Linux: `.new`/`.old` renames; Windows zip: the running exe becomes `foreskin.exe.old`, the folder contents are replaced) or runs the setup silently, then offers "Restart"/"Later" (Restart and the setup go through the unsaved-graph prompt of Quit). Progress "Downloading <file>... N%" with Cancel; errors show "Update failed: <error>. See log for more details" with "Open release page". Leftovers are removed on start | `crates/foreskin-update` (`kind.rs`, `apply.rs`, `checksum.rs`, `swap.rs`), `main_window/update.rs`, `.github/workflows/release.yml`, `packaging/windows/foreskin.iss` |

## Ported tests

C# test (`ForemanTest/`) -> Rust test. `data/`, `graph/` and `app/` are
`crates/foreskin-{data,graph,app}/src/`. Setup hooks (`[TestInitialize]` etc.) are not listed.

| C# test | Rust test |
|---|---|
| **`DataCacheTests`** | `data/load/tests/data_cache.rs` unless named |
| `VanillaPreset_FilesExist` | `vanilla_preset_files_exist` |
| `IconCacheFiles_BundledPresets_AreValidFoic` | `icon_caches_of_bundled_presets_are_valid_foic` |
| `ReadPresetInfo_Vanilla_IncludesBaseMod` | `read_preset_info_vanilla_includes_base_mod` |
| `PrepPreset_Vanilla_ContainsIronPlateItem`, `..._ModCountMatchesReadPresetInfo` | `prep_preset_vanilla_contains_iron_plate_and_all_mods` |
| `TestPreset_Vanilla_ReturnsComparableErrorPackage` | `test_preset_vanilla_returns_comparable_error_package` |
| `TestPreset_Vanilla_KnownRecipeNotReportedMissing`, `..._BoilerPseudoRecipeMatchesDataCacheAmounts` | `test_preset_vanilla_knows_recipes_and_matches_the_boiler_amounts` |
| `ProcessImportedItemsSet_AddsMissingItemPlaceholder` | `process_imported_items_adds_missing_item_placeholder` (`data/model/cache/tests.rs`) |
| `ProcessImportedItemsSet_SkipsExistingAndDuplicateNames` | `process_imported_items_skips_existing_and_duplicate_names` (`data/model/cache/tests.rs`) |
| `ProcessImported{Assemblers,Modules,Beacons}Set_AddsMissing*` | `process_imported_entities_and_modules_add_placeholders` (`data/model/cache/tests.rs`) |
| `ProcessImportedQualitiesSet_MapsKnownQualityByLevel`, `..._CreatesMissingQualityWhenUnknown` | `imported_qualities_map_by_level_or_become_missing` |
| `ProcessImportedRecipesSet_LinksExistingRecipeByNameAndIo` | `imported_recipe_links_to_the_loaded_one` |
| `ProcessImportedRecipesSet_CreatesMissingRecipeWithKnownAndMissingItems`, `..._ReusesExistingMissingRecipeEntry` | `imported_unknown_recipe_becomes_missing_once` |
| `ProcessImportedPlantProcessesSet_CreatesMissingWhenUnknown` | `process_imported_plant_processes_creates_missing_when_unknown` (`data/model/cache/tests.rs`) |
| `Clear_KeepsForemanHelperObjects` | `clear_keeps_foreman_helper_objects` (`data/model/cache/tests.rs`) |
| `Clear_AfterLoad_RemovesQualitiesSciencePacksAndMissingSets`, `LoadAllData_Vanilla_ReloadOnFreshCacheReplacesPresetName` | `clear_after_load_removes_everything_and_reload_restores_it` |
| `LoadAllData_Vanilla_{LoadsCoreItemsWithoutIcons,IronPlateRecipeHasExpectedIoAndAssemblers,SteamFluidAndWaterExist,CollectionsHaveExpectedScale}` | `vanilla_core_items_recipes_and_helpers` |
| `LoadAllData_Vanilla_NuclearReactorAndSteamTurbineEnergyValues` | `vanilla_reactor_and_turbine_energy_values` |
| `LoadAllData_Vanilla_SciencePacksPopulatedAfterPostLoad` | `vanilla_science_packs_are_populated_and_ordered` (`data/load/tests/availability.rs`) |
| `LoadAllData_Vanilla_AvailableRecipesAreSubsetOfAllRecipes` | `vanilla_available_recipes_are_a_proper_subset` (`data/load/tests/availability.rs`) |
| `LoadAllData_Vanilla_BarrelRecipesFilteredWhenRecipeListsEnabled` | `vanilla_barrel_recipes_are_filtered_with_recipe_lists` (`data/load/tests/availability.rs`) |
| `LoadAllData_WithoutRecipeFilter_BarrelRecipeStaysAvailable` | `barrel_recipes_stay_available_without_recipe_lists` |
| `LoadAllData_Vanilla_DefaultQualityIsNormal`, `..._DefaultQualityDisplaysAsNormal` | `vanilla_default_quality_is_normal` |
| `LoadAllData_Vanilla_PlayerAssemblerRegisteredAfterEntityLoad` | `vanilla_player_and_rocket_assemblers_are_registered` |
| `LoadAllData_Vanilla_RocketLaunchRecipeUsesRocketAssembler`, `..._SatelliteRocketLaunchProductsAndIngredients` | `vanilla_satellite_rocket_launch` |
| `LoadAllData_Vanilla_ProductivityModuleLinkedToCraftingRecipes` | `vanilla_productivity_module_is_linked_to_crafting_recipes` |
| **`DataCacheAvailabilityFixpointTests`** | `data/load/post/fixpoint.rs` |
| `ItemAvailabilityFixpoint_SpoilResultStaysAvailable_WithoutCycling` | `spoil_result_stays_available_without_cycling` |
| `ItemAvailabilityFixpoint_ShouldRemainAvailable_IncludesSpoilAndPlantOrigins` | `should_remain_available_includes_spoil_and_plant_origins` |
| `PresetDataLoader_PostProcessQuality_CyclicNextQuality_DoesNotHang` | `cyclic_quality_chain_does_not_hang` |
| `DataLoadForm_OnFormClosing_WarnsWhenLoadStillInProgress` | not ported: the warning is missing (M1) |
| **`BaselineQualitiesTests`, `PresetCraftingCompatibilityTests`, `PresetExportFormatTests`, `PresetMissingSubgroupTests`** | `data/load/tests/rules.rs` |
| `GetDisplayName_returns_fixed_labels_for_baseline_tiers` | `baseline_tiers_have_fixed_labels` |
| `CollectRecipeCraftingCategories_{MergesExportedCategoryArrays,IncludesPrimaryAndAdditionalWhenNoCraftingCategoriesArray}` | `crafting_categories_merge_exported_arrays` |
| `ReadVersion_MissingProperty_ReturnsZero`, `ShowOutdatedWarningIfNeeded_OldVersion_RaisesMessage` | `export_without_version_is_outdated` |
| `ReadVersion_CurrentVersion_IsNotOutdated`, `ShowOutdatedWarningIfNeeded_CurrentVersion_DoesNotRaiseMessage` | `current_version_is_not_outdated` |
| `PresetDataLoader_ItemWithoutSubgroup_UsesMissingSubgroup` | `item_without_subgroup_uses_the_missing_subgroup` |
| `PresetDataLoader_RecipeWithoutSubgroup_UsesMissingSubgroup` | `recipe_without_subgroup_uses_the_missing_subgroup` |
| **`FactorioBenchmarkRunnerTests`** | `data/import/tests/runner.rs` |
| `IsCrashOutput_DetectsSigSegvAndCrashHandler` | `is_crash_output_detects_sig_segv_and_crash_handler` |
| `IsCrashOutput_NormalExportOutput_IsFalse` | `is_crash_output_normal_export_output_is_false` |
| **`FluidMiningExportTests`, `PyanodonBoilerExportTests`, `SEKrastorioSatelliteTelemetryTests`** | `data/load/tests/exports.rs` |
| `VanillaPreset_UraniumOre_RequiredFluidIsExportedAsString` | `vanilla_uranium_ore_exports_required_fluid_as_string` |
| `Vanilla_UraniumExtraction_{IncludesFluidIngredient,IsAvailableForNodeSelection,IsLinkedToAMiner}` | `vanilla_uranium_extraction_has_fluid_unlocks_and_miners` |
| `PyanodonPreset_{JsonListsResourcesWithRequiredFluid,AllRequiredFluidNamesAreJsonStrings}` | `pyanodon_has_fluid_mining_resources_with_string_fluid_names` |
| `Pyanodon_AllFluidMiningExtractions_{HaveFluidIngredients,AreAvailableForNodeSelection,AreLinkedToMiners}` | `pyanodon_fluid_mining_extractions_have_fluid_unlocks_and_miners` |
| `Pyanodon_OilBoiler_ExportsWaterToSteam_InPresetJson` | `pyanodon_oil_boiler_exports_water_to_steam` |
| `Pyanodon_OilBoiler_AndBoiler_LinkedToWaterSteam250` | `pyanodon_boilers_share_the_water_to_steam_250_recipe` |
| `LoadAllData_SEKrastorio_SatelliteLaunchProducesTelemetry` | `se_krastorio_satellite_launch_produces_telemetry` |
| `SEKrastorio_SatelliteTelemetrySink_SolvesNonZeroRates` | not ported |
| **`PyanodonPresetIntegrityTests`, `PyanodonPresetCoverageAuditTests`** | `data/load/tests/pyanodon.rs` |
| `Pyanodon_Audit_WritePresetVsCacheReport` | `audit_preset_against_cache` |
| `Pyanodon_AllExportedCraftingRecipes_AreLoadedOrNeverCraftableInGame` | `craftable_exported_recipes_are_loaded_and_only_uncraftable_ones_omitted` |
| `Pyanodon_CraftableExportedRecipes_HaveAssemblers` | `craftable_exported_recipes_have_assemblers` |
| `Pyanodon_HiddenExportedRecipes_WithMachines_AreInCache_DisabledByDefault` | `hidden_recipes_with_machines_are_cached_and_disabled` |
| `Pyanodon_AllExported{ItemsAndFluids,Technologies}_AreInCache` | `all_exported_items_fluids_and_technologies_are_cached` |
| `Pyanodon_HideFromPlayerCrafting_RecipesExcludePlayerAssembler` | `machine_only_recipes_exclude_the_player_assembler` |
| `Pyanodon_AllResources_HaveExtractionRecipesInCache` | `all_resources_have_extraction_recipes` |
| **`SettingsFormEnabledObjectsTests`** | `data/enabled/tests.rs` |
| `EnabledObjectsIconIndex_ReusesSameBitmapReference` | `icon_index_reuses_the_same_icon` |
| `SettingsForm_LoadUnfilteredLists_DeduplicatesSharedRecipeIcons` | `recipes_sharing_an_icon_share_one_image` |
| `SettingsForm_UpdateEnabledStatus_QualityVirtualListSizeDoesNotAccumulate` | not ported: WinForms virtual list |
| **`SolverTest`** | `graph/solver/tests.rs` |
| `TestBasicSolve` | `basic_solve` |
| `TestBasicRecipe` | `basic_recipe` |
| `TestRecipeThatReducesItems` | `recipe_that_reduces_items` |
| `TestRecipeThatMultipliesItems` | `recipe_that_multiplies_items` |
| `TestRecipeWithUnevenInputOutputRatio` | `recipe_with_uneven_input_output_ratio` |
| `TestMultipleInput` | `multiple_input` |
| `TestMultipleOutput` | `multiple_output` |
| `TestFixedSupply` | `fixed_supply` |
| `TestFixedRecipe` | `fixed_recipe` |
| `TestPartialGraph` | `partial_graph` |
| `TestSingleFixedRecipe` | `single_fixed_recipe` |
| `TestDisjointGraph` | `disjoint_graph` |
| `TestRecipeLinkedToSelf` | `recipe_linked_to_self` |
| `TestCycle` | `cycle` |
| `TestNoInputRecipe` | `no_input_recipe` |
| `TestRecipeWithEfficiencyBonus` | `recipe_with_efficiency_bonus` |
| `TestRecipeCanBeOverSupplied` | `recipe_can_be_over_supplied` |
| `TestMinimizeOverSupply` | `minimize_over_supply` |
| `TestOverProduction` | `over_production` |
| `TestUnderProduction` | `under_production` |
| `TestPreferUseOfOverSupplyThanFromSuppliers` | `prefer_use_of_over_supply_than_from_suppliers` |
| `TestPassThroughDoesNotAlterSolve` | `passthrough_does_not_alter_solve` |
| **`FlowchartLoadTests`** | `graph/save/tests/flowchart.rs` |
| `Flowchart_Load_EndToEnd_MatchesPresetAndImportsAllNodes` | `flowchart_matches_the_preset_and_imports_every_node` |
| **`GraphSaveSerializerTests`** | `graph/save/tests/mod.rs` unless named |
| `SerializeProductionGraph_ProducesExpectedDocumentShape` | `serialized_graph_has_the_expected_shape` |
| `GraphSaveCodec_BuildProductionGraph_MatchesJsonRoundTrip`, `GraphSaveCodec_ReadProductionGraph_MatchesSerializedChain` | `reading_matches_the_built_document` |
| `GraphSaveCodec_ReadProductionGraph_InvalidObject_ReturnsNull` | `another_object_is_not_a_graph` |
| `GraphSaveCodec_Annotations_RoundTripThroughViewerDocument` | `annotations_round_trip_through_a_viewer_document` |
| `GraphSaveCodec_ReadGraphPayload_AcceptsViewerSaveFile` | `a_graph_payload_may_be_a_viewer_file` |
| `GraphSaveLoader_LoadFromDocument_MatchesInsertNodesFromFragment` | `loads_from_a_document_and_from_its_json` |
| `SerializeProductionGraph_SecondSerializeMatchesFirst` | `serializing_twice_gives_the_same_text` |
| `Flowchart_LoadedGraphSerialize_IsStableAndDiffersFromRawFile` | `flowchart_graph_is_written_with_the_same_values` (`graph/save/tests/flowchart.rs`) |
| `SerializeProductionGraph_RoundTrip_RestoresNodesLinksAndSolverSettings` | `round_trip_restores_nodes_links_and_solver_settings` |
| `SerializeProductionGraph_SubsetHonorsSerializeNodeIdSet` | `only_the_chosen_nodes_are_saved` |
| `GraphSaveCodec_ReadNodeCopyOptions_MatchesSerializedPayload` | `node_copy_options_are_read_back` |
| `SerializeNodeCopyOptions_RoundTrip_RestoresAssemblerAndModules` | `node_copy_options_restore_the_setup` |
| `SerializeKeyNodeClipboard_ParsesLegacyTupleKeys` | `key_node_clipboard_uses_the_tuple_keys` |
| `ReadViewer_LegacySaveVersion_ReturnsNull` | `a_legacy_save_version_is_rejected` |
| **`ItemQualityNodeDiagnosticsTests`** | `graph/nodes/{item_quality,passthrough,spoil}.rs` |
| `SupplierAndConsumer_SameErrorState_WhenQualityNotAvailable` | `supplier_and_consumer_same_error_state_when_quality_not_available` |
| `SupplierAndConsumer_SameWarningState_WhenItemDisabled` | `supplier_and_consumer_same_warning_state_when_item_disabled` |
| `ItemQualityNodeMessages_ItemDisabled_UsesItemFriendlyName` | `item_disabled_message_uses_item_friendly_name` |
| `Passthrough_ToString_DescribesPassthroughNode` | `describe_names_passthrough_node` |
| `Passthrough_NewNode_UsesGraphDefaultSimpleDraw` | `new_node_uses_graph_default_simple_draw` |
| `Spoil_ToString_IncludesInputOutputAndQualities` | `to_string_includes_input_output_and_qualities` |
| `Spoil_InvalidSpoilResult_MessageDescribesMismatch` | `invalid_spoil_result_message_describes_mismatch` |
| **`Graph/LinkCheckerTests`** | `graph/links/checker/tests.rs` |
| `IsPossibleConnection_ValidItemFlow_ReturnsTrue` | `valid_item_flow_is_possible` |
| `IsPossibleConnection_WrongItem_ReturnsFalse` | `wrong_item_is_not_possible` |
| `IsPossibleConnection_IncompatibleFluidTemperatures_ReturnsFalse` | `incompatible_fluid_temperatures_are_not_possible` |
| `IsPossibleConnection_CompatibleFluidTemperatures_ReturnsTrue` | `compatible_fluid_temperatures_are_possible` |
| `CreateLink_InvalidTemperature_MarksLinkInvalid` | `creating_a_link_with_wrong_temperature_marks_it_invalid` |
| `{IsPossibleConnection,GetTemperatureRange}_ViewModelOverload_*` | not ported: no view model overloads |
| `KeyNode_PropertyChanged_*`, `KeyNodeTitle_PropertyChanged_*` | not ported: no controllers or change notifications |
| **`Graph/GraphAutoconnectTests`** | `graph/session/tests/autoconnect.rs` |
| `ConnectDisconnectedInputs_LinksSupplierToConsumer` | `links_a_supplier_to_a_consumer` |
| `ConnectDisconnectedInputs_DoesNotSelfConnectPassthrough` | `does_not_connect_a_passthrough_to_itself` |
| `ConnectDisconnectedInputs_PrefersNearestSupplier` | `prefers_the_nearest_supplier` |
| **`Graph/ProductionGraphSession{,Bridge,Coverage}Tests`, `Graph/NodeViewModelDiagnosticsTests`** | `graph/session/tests/session.rs` unless named |
| `CreateSupplierNode_RegistersViewModelWithMatchingEpoch` | `create_supplier_node_has_a_view_model` |
| `CreateLink_RegistersLinkViewModelBetweenNodes`, `TryGetDomainLink_RoundTripsLinkFromViewModel` | `create_link_has_a_view_model_between_the_nodes` |
| `DeleteNode_RemovesViewModelFromSession`, `DeleteNode_RemovesConnectedLinkViewModels` | `delete_node_removes_its_view_model_and_links` |
| `ClearGraph_ResetsSessionViewModels`, `ClearGraph_InvalidatesPriorNodeIdsAndUsesNewEpoch` | `clear_resets_views_and_starts_a_new_epoch` |
| `NodeValuesUpdated_NotifiesViewModelListeners`, `SessionEvents_FireOnCreateAndDelete`, `NodeStateChanged_FiresWhenLinkCompletesConsumer` | `events_follow_creation_deletion_and_recalculation` |
| `Session_TryGetDomain_ResolvesEveryViewModel`, `ViewModel_GetErrorsAndWarnings_MatchDomainNodes_ForSimpleChain`, `{Recipe,Supplier}NodeViewModel_GetErrorsAndWarnings_*` | `view_errors_and_warnings_are_the_nodes` |
| `RecipeNodeViewModel_CalculationMethods_MatchDomainRecipeNode`, `TryGetDomainNode_RoundTripsRecipeNodeFromViewModel` | `recipe_view_matches_the_node` |
| `LinkViewModel_Throughput_MatchesDomainLinkAfterSolve` | `solved_views_show_rates_and_link_throughput` |
| `Attach_BackfillsExistingDomainNodesAndLinks` | `a_session_over_an_existing_graph_shows_all_of_it` |
| `LoadProductionGraphDocument_WithAttachedSession_RegistersAllViewModels` | `a_loaded_document_has_view_models_for_everything` |
| `CreateNodeViewModels_AllPrimaryNodeTypes_UseTypedViewModels`, `Create{Spoil,Plant}Node_Registers*ViewModel` | `every_node_kind_has_its_own_view` |
| `Editor_SetLocation_UpdatesViewModelLocation`, `Editor_SetDirection_UpdatesViewModelDirection` | `location_and_direction_reach_the_view` |
| `DeleteLink_RemovesLinkViewModelAndClearsEndpointLinkLists` | `delete_link_empties_the_tabs_of_both_ends` |
| `Flowchart_Load_WithAttachedSession_BackfillsAllViewModels` | `flowchart_loads_and_solves_without_errors` (`graph/session/tests/flowchart.rs`) |
| `Editor_RequestNodeController_ReturnsControllersForCreatedNodes` | not ported: no node controllers |
| `RecipeNodeViewModel_BuildingTotals_MatchDomainAggregation` | not ported |
| `Attach_IsIdempotent_*`, `Detach_StopsSynchronizingNewDomainNodes` | not ported: no attach / detach |
| **`Annotations/*`** | `graph/annotations/tests.rs` unless named |
| `ReadAnnotations_RoundTripsWirePayload` | `read_annotations_round_trips_the_wire_payload` |
| `ReadAnnotations_MissingArray_ReturnsNull` | `read_annotations_without_an_array_is_none` |
| `MergeAnnotationsIntoFragment_AddsAnnotationsArray` | `merging_adds_the_annotations_array` |
| `MergeAnnotationsIntoFragment_InvalidJson_ReturnsOriginal` | `merging_into_invalid_json_returns_it_unchanged` |
| `SerializeDeserialize_TextAnnotation_RoundTrips` | `text_annotation_round_trips` (`graph/save/tests/annotations.rs`) |
| `SerializeDeserialize_ShapeAnnotation_RoundTrips` | `shape_annotation_round_trips` (`graph/save/tests/annotations.rs`) |
| `DeserializeListFromRoot_UnknownType_SkipsEntry` | `an_unknown_type_is_skipped` (`graph/save/tests/annotations.rs`) |
| `Compute_EmptyGraphAndNoAnnotations_ReturnsEmpty` | `export_bounds_of_nothing_are_empty` |
| `Compute_GraphOnly_ReturnsGraphBounds` | `export_bounds_of_a_graph_are_its_own` |
| `Compute_AnnotationsOnly_IncludesPadding` | `export_bounds_of_annotations_only_are_padded` |
| `Compute_AnnotationOutsideGraph_ExpandsBounds` | `an_annotation_outside_the_graph_grows_the_bounds` |
| `ScaledDimensions_NeverReturnZero` | `scaled_dimensions_are_never_zero` |
| `FullGraphExport_AnnotationsOnly_DoesNotThrow` | `a_layer_of_annotations_only_can_be_exported` |
| `FitBoxToTextAtCenter_PreservesCenter` | `fit_box_to_text_preserves_the_center` (`app/canvas/annotations/tests.rs`) |
| `SetFontSizeInPoints_GrowsBoxWhenFitted` | `a_larger_font_grows_the_fitted_box` (`app/canvas/annotations/tests.rs`) |
| `MeasureBoxForText_EmptyText_ReturnsMinimumSize` | `measure_box_for_empty_text_is_the_minimum` |
| `MeasureBoxForText_LabelText_IsLargerThanMinimum` | `measure_box_for_label_text_is_larger_than_the_minimum` (`app/canvas/annotations/tests.rs`) |
| `ComputeResizeFontSize_DoublesBox_DoublesFont` | `doubling_the_box_doubles_the_font` |
| `ComputeResizeFontSize_InvalidStartSize_ReturnsStartFont` | `an_invalid_start_size_keeps_the_font` |
| `ComputeResizeFontSize_ClampsToMaximum` | `the_font_is_clamped_to_the_maximum` |
| `NearlyEqualFontSize_WithinTolerance_ReturnsTrue` | `nearly_equal_font_sizes` |
| **`ChooserLayoutTests`** | `app/chooser/layout/tests.rs` |
| `GroupIconSizeForCell_MatchesDesignRatioAtFullCell` | `group_icon_size_matches_design_ratio_at_full_cell` |
| `GroupIconSizeForCell_ScalesDownWithCell` | `group_icon_size_scales_down_with_cell` |
| `GroupIconSizeForCell_ClampsToMinimum` | `group_icon_size_clamps_to_minimum` |
| `GroupIconSizeForCell_DoesNotExceedDesignGroup` | `group_icon_size_does_not_exceed_design_group` |
| `FooterButtonHeightForCell_MatchesDesignRatioAtFullCell` | `footer_button_height_matches_design_ratio_at_full_cell` |
| `FooterButtonHeightForCell_ScalesDownWithCell` | `footer_button_height_scales_down_with_cell` |
| `FooterButtonHeightForCell_ClampsToMinimum` | `footer_button_height_clamps_to_minimum` |
| `FooterButtonHeightForCell_DoesNotExceedDesignHeight` | `footer_button_height_does_not_exceed_design_height` |
| `FooterButtonFontSizeForCell_MatchesDesignRatioAtFullCell` | `footer_font_matches_design_ratio_at_full_cell` |
| `FooterButtonFontSizeForCell_ScalesDownWithCell` | `footer_font_scales_down_with_cell` |
| `FooterButtonFontSizeForCell_ClampsToMinimum` | `footer_font_clamps_to_minimum` |
| `ChooserIconGrid_ScrollBarWidth_MatchesSystemVerticalScrollbarWidth` | `the_grid_reserves_exactly_the_scrollbar_beside_the_cells` |
| `ItemChooser_HeightFitsShortViewer` | `the_item_chooser_fits_a_short_viewer` |
| `ItemChooser_NoRightDeadSpaceWhenViewerShrinks` | `no_dead_space_beside_the_content_when_the_viewer_shrinks` |
| `ChooserIconGrid_ApplyLayout_SizesGridToCellCount` | `the_grid_is_sized_to_the_cell_count` |
| `ChooserIconGrid_ApplyLayout_RoundsUpToMinOuterWidth` | `the_grid_rounds_up_to_the_minimum_outer_width` |
| `ChooserIconGrid_ApplyLayout_ShrinksWhenHeightLimited` | `the_grid_shrinks_when_the_height_is_limited` |
| `ChooserIconGrid_ScrollBarWidth_UnchangedWhenParentFlowPanelIsWider`, `ItemChooser_ScrollBarWidth_MatchesSystemWidthAfterShow` | not ported: live WinForms layout |
| **`EditPanelScreenLayoutTests`** | `app/editors/layout.rs` |
| `ClampRectToViewer_KeepsBoundsInsideViewer` | `clamp_rect_to_viewer_keeps_bounds_inside_viewer` |
| `ClampRectToViewer_ShiftsUpWhenPanelExtendsBelowViewer` | `clamp_rect_to_viewer_shifts_up_when_panel_extends_below_viewer` |
| `ClampRectToViewer_ShiftsDownWhenPanelExtendsAboveViewer` | `clamp_rect_to_viewer_shifts_down_when_panel_extends_above_viewer` |
| `GetShiftToFit_UnionOfTwoPanels_UsesSingleDeltaForBoth` | `get_shift_to_fit_union_of_two_panels_uses_single_delta_for_both` |
| `FitsViewer_ReturnsTrueForBoundsAlreadyInside` | `fits_viewer_returns_true_for_bounds_already_inside` |
| **`ProductionGraphViewerEditTests`, `BeaconElementDrawTests`** | files named |
| `AddDisconnectedRecipe_CreatesRecipeNode_WithoutBaseItem` | `a_disconnected_recipe_needs_no_base_item` (`graph/session/tests/commands.rs`) |
| `ItemChooser_StaysFullyVisibleWhenOpenedNearViewerEdge` | `the_panel_opens_up_and_left_of_the_anchor_inside_the_viewer` (`app/chooser/layout/tests.rs`) |
| `MouseDown_OnAlreadySelectedNode_PreservesMultiSelection`, `MouseDown_OnUnselectedNode_ClearsExistingSelection` | `pressing_a_node_keeps_or_clears_the_selection` (`app/canvas/interact/controller/tests.rs`) |
| `BeaconElement_Draw_WithMoreThanSixBeaconModules_DoesNotThrow` | `recipe_nodes_with_more_than_six_modules_are_drawn` (`app/canvas/tests.rs`) |
| `Edit{,Recipe}Node_DoesNotChangeViewOffset_WhenPanelsWouldClip`, `ItemChooser_ClosesOnGraphClick_AndSelectsWithoutException` | not ported |
| `RecipeChooser_*`, `EditRecipePanel_*`, `EditFlowPanel_*`, `ItemChooser_SizeMatchesContentAfterShow`, `FloatingTooltipControl_*` | not ported: live WinForms control layout |
| **`UserMessagesTests`, `ErrorLoggingTests`** | none |
| `Show_*`, `UseHandler_NestedScopesRestoreInOrder` | not ported: no replaceable message handler |
| `LogException_AndLogLine_DoNotThrow` | not ported |
