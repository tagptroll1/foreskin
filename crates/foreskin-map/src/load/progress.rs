//! What a map load is doing, for the app to show, and how long each part took.

use std::time::Instant;

/// A part of loading a map, in the order they happen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadStage {
    ReadingMapCache,
    RunningFactorio,
    ReadingExport,
    StoringMapCache,
    BuildingSprites,
    StoringSprites,
    ReadingSprites,
}

impl LoadStage {
    pub fn label(self) -> &'static str {
        match self {
            Self::ReadingMapCache => "Reading the cached map",
            Self::RunningFactorio => "Running Factorio to export the map",
            Self::ReadingExport => "Reading the exported map",
            Self::StoringMapCache => "Caching the map",
            Self::BuildingSprites => "Making sprites",
            Self::StoringSprites => "Caching sprites",
            Self::ReadingSprites => "Reading the cached sprites",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoadProgress {
    pub stage: LoadStage,
    /// Done / total, only where the work can be counted.
    pub fraction: Option<f32>,
}

/// Reports each stage as it starts and logs how long the one that ended took.
pub struct Stages<'a> {
    sink: &'a dyn Fn(LoadProgress),
    current: Option<(LoadStage, Instant)>,
}

impl<'a> Stages<'a> {
    pub fn new(sink: &'a dyn Fn(LoadProgress)) -> Self {
        Self { sink, current: None }
    }

    pub fn enter(&mut self, stage: LoadStage) {
        self.finish();
        (self.sink)(LoadProgress { stage, fraction: None });
        self.current = Some((stage, Instant::now()));
    }

    /// Progress inside the current stage.
    pub fn fraction(&self, fraction: f32) {
        if let Some((stage, _)) = self.current {
            (self.sink)(LoadProgress {
                stage,
                fraction: Some(fraction),
            });
        }
    }

    fn finish(&mut self) {
        if let Some((stage, started)) = self.current.take() {
            log::info!(
                "map load: {} took {:.2} s",
                stage.label(),
                started.elapsed().as_secs_f32()
            );
        }
    }
}

// Also logs the stage an error or a cancel cut short.
impl Drop for Stages<'_> {
    fn drop(&mut self) {
        self.finish();
    }
}
