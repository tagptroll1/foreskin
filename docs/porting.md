# Porting map

C# (`reference/foreman2/Foreman/...`) -> Rust. Status: todo / wip / done.

| C# area | Rust | Status |
|---|---|---|
| `DataCaching/DataTypes/*` (items, recipes, entities, quality, tech) | `foreskin-data::model` | done |
| `DataCaching/DataCache.cs`, `InfoPackageClasses.cs`, `Loading/DataCache{Store,Bootstrap,ImportHandlers,FluidLimits,RecipeFilters}.cs` | `foreskin-data::model` (`LoadAllData` belongs to `load`) | done |
| `DataCaching/ForemanIconCacheFile.cs`, `IconCache.cs` (FOIC `.dat`) | `foreskin-data::icons` | wip (`CombineIcons` not ported) |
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
| `ProductionGraphView/*` (canvas, elements, links, grid, annotations), `Controls/GraphicsStuff.cs` | `foreskin-app::canvas` | wip (done: view, grid, selection, moving, delete, node frame, tabs, links, supplier/consumer/passthrough/spoil/plant nodes, recipe nodes (`canvas/recipe`) with level of detail, simple and icon views, link dragging and context menus (`canvas/interact`), clipboard, autoconnect, tooltips and the selection summary (`canvas/tooltips`), `PointingArrowRenderer` (`canvas/guide_arrows`), annotations (`canvas/annotations`)) |
| `Forms/MainForm*` (top bar, file flows), `UserMessages.cs`, `DataReloadForm*`, `DataCaching/ErrorLogging.cs`, `AppVersion.cs`, `Program.cs` | `foreskin-app::{main_window,document,loading,messages,logging,paths,icons}` | wip (Export Image opens `export::ExportWindow`; Show Graph Summary opens `summary::SummaryWindow`; Settings opens `settings::SettingsWindow`, a preset change goes through `Pending::Reload`) |
| `Controls/IRChooserPanel*`, `ChooserIconGrid`, `ChooserLayout`, `RecipeToolTip`, `ProductionGraphViewer.{AddItem,AddNewNode}`, `EditPanelScreenLayout.GetChooserTopLeft` | `foreskin-app::chooser` | done (`RecipePanel` is not part of the chooser; the card is `canvas::tooltips::recipe_card`) |
| `Controls/EditRecipePanel*`, `EditFlowPanel*`, `ProductionGraphViewer.{EditNode,EditRecipeNode}`, `EditPanelScreenLayout`, `EditPanelViewportLayout` | `foreskin-app::editors` | done |
| `Forms/SettingsForm*`, `SciencePacksLoadForm`, `SavefileLoadForm` | `foreskin-app::settings::{options,window,presets_tab,enabled_tab,graph_tab,science}` | wip (presets, enabled objects with science pack selection and graph options are done. Import new preset and load enabled objects from a save file open `presets::{import,savefile}`; compare presets opens `presets::compare`. Not ported: deleting presets, multi-select check toggling in the object lists, the recipe tooltip on hover in the recipe list, "Enable Dark Mode" only switches the graph canvas) |
| `DataCaching/{FactorioPathsProcessor,FactorioInstallValidator,Factorio*Helper,FactorioBenchmarkRunner,IconCacheProcessor}.cs`, logic of `Forms/{PresetImportForm,SavefileLoadForm}.cs`, `Mods/*` (Lua in `assets/mods`) | `foreskin-data::import` | done |
| `Forms/PresetImportForm*` (dialog), `SavefileLoadForm*` (dialog), `DataReloadForm` (import progress) | `foreskin-app::presets::{import,savefile}` | done (name rules and checks, progress and cancel, overwrite and missing-icons questions) |
| `PresetSelectionForm*`, `ProductionGraphViewer.ResolveChosenPresetAsync` | `foreskin-app::presets::select`, `main_window::preset_choice` | done (opening a graph compares the presets on a thread: the graph's own preset if it matches, else the selection window; `Reload` and `New` skip it) |
| `Forms/PresetComparatorForm*` | `foreskin-data::compare` (diff, row colors, filters), `foreskin-app::presets::compare` (window) | done (new Qualities tab; the window is opened from the Presets tab of Settings with 2+ presets. Not ported: icons in the lists, the recipe tooltip drawing (a plain text hover shows both sides), the preset lists are the valid presets rather than `.pjson` + `.dat` files) |
| `Forms/GraphSummaryForm*` | `foreskin-graph::summary` (tables, rows, sorting, filters, CSV text; `summarize`), `foreskin-app::summary` (window) | done (buildings, items/fluids and key nodes tabs with the C# columns, texts, sorting and filters; "Export CSV" is "Copy as text" and copies the same CSV to the clipboard; the lists are `egui::Grid`s since `egui_extras` is not a dependency) |
| `Forms/ImageExportForm*`, the `FullGraph` mode of `ProductionGraphViewer.Paint` | `foreskin-app::export` (form, offscreen render, see "Image export"), `canvas::graph` (drawing shared with the canvas) | done |
| `Properties/Settings*`, `Settings.cs` | `foreskin-app::settings::store` | done |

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
- Import also searches the Linux Steam directories and `~/.factorio` for installs.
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
