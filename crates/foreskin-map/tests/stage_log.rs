//! Each stage that ends logs how long it took. Its own test binary: the logger is global.

use std::sync::Mutex;

use foreskin_map::load::{LoadStage, Stages};
use log::{Level, Log, Metadata, Record};

static RECORDS: Mutex<Vec<(Level, String)>> = Mutex::new(Vec::new());

struct Capture;

impl Log for Capture {
    fn enabled(&self, _: &Metadata) -> bool {
        true
    }

    fn log(&self, record: &Record) {
        RECORDS
            .lock()
            .unwrap()
            .push((record.level(), record.args().to_string()));
    }

    fn flush(&self) {}
}

#[test]
fn a_finished_stage_logs_its_duration_at_info() {
    log::set_logger(&Capture).unwrap();
    log::set_max_level(log::LevelFilter::Info);
    {
        let mut stages = Stages::new(&|_| {});
        stages.enter(LoadStage::ReadingMapCache);
        stages.enter(LoadStage::ReadingSprites);
        // The second stage is still running: only the first has been logged.
        assert_eq!(RECORDS.lock().unwrap().len(), 1);
    }
    let records = RECORDS.lock().unwrap();
    assert_eq!(records.len(), 2);
    for ((level, message), stage) in records
        .iter()
        .zip([LoadStage::ReadingMapCache, LoadStage::ReadingSprites])
    {
        assert_eq!(*level, Level::Info);
        let prefix = format!("map load: {} took ", stage.label());
        assert!(message.starts_with(&prefix) && message.ends_with(" s"), "{message}");
    }
}
