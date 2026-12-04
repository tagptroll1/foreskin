# Porting map

C# (`reference/foreman2/Foreman/...`) -> Rust. Status: todo / wip / done.

| C# area | Rust | Status |
|---|---|---|
| `DataCaching/DataTypes/*` (items, recipes, entities, quality, tech) | `foreskin-data::model` | todo |
| `DataCaching/ForemanIconCacheFile.cs`, `IconCache.cs` (FOIC `.dat`) | `foreskin-data::icons` | todo |
| `DataCaching/Loading/*`, `PresetProcessor.cs`, `PresetJson.cs` (preset load + post-processing) | `foreskin-data::load` | todo |
| `Models/Nodes/*`, `Models/ProductionGraph.cs`, `Models/*Selector.cs`, `QualityPairs.cs`, `LinkChecker.cs` | `foreskin-graph::{graph,nodes}` | todo |
| `Models/Solver/*` (OR-Tools GLOP) | `foreskin-graph::solver` (good_lp + HiGHS) | todo |
| `Serialization/*` (`.fjson` v7/v8) | `foreskin-graph::save` | todo |
| `Graph/*` (session, editor, autoconnect, view models) | `foreskin-graph::session` | todo |
| `ProductionGraphView/*` (canvas, elements, links, grid, annotations) | `foreskin-app::canvas` | todo |
| `Forms/MainForm*` (top bar) | `foreskin-app::main_window` | todo |
| `Controls/IRChooserPanel*`, `ChooserIconGrid`, `ChooserLayout` | `foreskin-app::chooser` | todo |
| `Controls/EditRecipePanel*`, `EditFlowPanel*` | `foreskin-app::editors` | todo |
| `Forms/SettingsForm*`, `SciencePacksLoadForm`, `SavefileLoadForm` | `foreskin-app::settings` | todo |
| `Forms/PresetImportForm*`, `FactorioPathsProcessor`, `Factorio*Helper`, `Mods/*` | `foreskin-data::import` + `foreskin-app::preset_import` | todo |
| `Forms/PresetComparatorForm*`, `PresetSelectionForm*`, `DataReloadForm*` | `foreskin-app::presets` | todo |
| `Forms/GraphSummaryForm*` | `foreskin-app::summary` | todo |
| `Forms/ImageExportForm*` | `foreskin-app::export` | todo |
| `Properties/Settings*`, `Settings.cs` | `foreskin-app::settings::store` | todo |
