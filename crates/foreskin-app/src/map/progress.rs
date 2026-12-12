//! The window shown while a map loads.

use std::time::Duration;

use eframe::egui;
use foreskin_map::load::LoadProgress;

use super::job::LoadJob;

/// What the window says: the stage, the done fraction if it can be counted, the elapsed time.
fn status(progress: Option<LoadProgress>, elapsed: Duration) -> (&'static str, Option<f32>, String) {
    (
        progress.map_or("Starting", |progress| progress.stage.label()),
        progress.and_then(|progress| progress.fraction),
        format!("Elapsed: {} s", elapsed.as_secs()),
    )
}

/// Shows the stage of `job`; true if Cancel was clicked.
pub fn show(ctx: &egui::Context, job: &mut LoadJob) -> bool {
    let (stage, fraction, elapsed) = status(job.progress().copied(), job.elapsed());
    // The seconds tick even when no stage changes.
    ctx.request_repaint_after(Duration::from_secs(1));
    egui::Modal::new(egui::Id::unique("map-load"))
        .show(ctx, |ui| {
            ui.set_width(300.0);
            ui.label("Loading map...");
            ui.label(stage);
            match fraction {
                Some(fraction) => ui.add(egui::ProgressBar::new(fraction).show_percentage()),
                None => ui.add(egui::ProgressBar::new(0.0).animate(true)),
            };
            ui.label(elapsed);
            ui.button("Cancel").clicked()
        })
        .inner
}

#[cfg(test)]
mod tests {
    use foreskin_map::load::LoadStage;

    use super::*;

    #[test]
    fn the_window_says_starting_until_a_stage_is_reported() {
        let (stage, fraction, elapsed) = status(None, Duration::from_millis(2900));
        assert_eq!((stage, fraction), ("Starting", None));
        assert_eq!(elapsed, "Elapsed: 2 s");
    }

    #[test]
    fn only_a_counted_stage_has_a_fraction() {
        let waiting = LoadProgress {
            stage: LoadStage::RunningFactorio,
            fraction: None,
        };
        let (stage, fraction, _) = status(Some(waiting), Duration::from_secs(12));
        assert_eq!((stage, fraction), ("Running Factorio to export the map", None));

        let building = LoadProgress {
            stage: LoadStage::BuildingSprites,
            fraction: Some(0.25),
        };
        let (stage, fraction, elapsed) = status(Some(building), Duration::from_secs(12));
        assert_eq!((stage, fraction), ("Making sprites", Some(0.25)));
        assert_eq!(elapsed, "Elapsed: 12 s");
    }
}
