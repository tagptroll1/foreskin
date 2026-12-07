// No console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use foreskin_app::main_window::MainWindow;
use foreskin_app::paths::{AppPaths, UserPaths};
use foreskin_app::settings::store::SettingsStore;

fn main() -> anyhow::Result<()> {
    let user = UserPaths::system()?;
    // The app still runs without a log file; there is nowhere else to report it.
    if let Err(error) = foreskin_app::logging::init(&user.log) {
        eprintln!("cannot write {}: {error}", user.log.display());
    }
    let paths = AppPaths::resolve(user)?;
    let settings = SettingsStore::load(paths.user.settings.clone());

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Foreskin")
            .with_inner_size([950.0, 761.0])
            .with_min_inner_size([950.0, 400.0])
            .with_maximized(true),
        ..Default::default()
    };
    eframe::run_native(
        "Foreskin",
        options,
        Box::new(|cc| Ok(Box::new(MainWindow::new(&cc.egui_ctx, paths, settings)))),
    )
    .map_err(|error| anyhow::anyhow!("{error}"))
}
