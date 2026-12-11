use std::sync::{Mutex, Once};

use tracing::log::{self, LevelFilter, Log, Metadata, Record};

static LINES: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Recorder;

impl Log for Recorder {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.target().starts_with("app::") || metadata.target() == "laravel::mail"
    }

    fn log(&self, record: &Record<'_>) {
        if self.enabled(record.metadata()) {
            LINES
                .lock()
                .unwrap()
                .push(format!("{} {} {}", record.level(), record.target(), record.args()));
        }
    }

    fn flush(&self) {}
}

pub struct Logs {
    from: usize,
}

impl Logs {
    pub fn lines_containing(&self, text: &str) -> Vec<String> {
        LINES.lock().unwrap()[self.from..]
            .iter()
            .filter(|line| line.contains(text))
            .cloned()
            .collect()
    }
}

pub fn capture_logs() -> Logs {
    static INSTALLED: Once = Once::new();
    INSTALLED.call_once(|| {
        log::set_logger(&Recorder).unwrap();
        log::set_max_level(LevelFilter::Trace);
    });

    Logs {
        from: LINES.lock().unwrap().len(),
    }
}
