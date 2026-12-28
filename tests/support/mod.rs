use std::sync::{Mutex, Once};
use std::thread::{self, ThreadId};

use tracing::log::{self, LevelFilter, Log, Metadata, Record};

static LINES: Mutex<Vec<(ThreadId, String)>> = Mutex::new(Vec::new());

struct Recorder;

impl Log for Recorder {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.target().starts_with("app::") || metadata.target() == "laravel::mail"
    }

    fn log(&self, record: &Record<'_>) {
        if self.enabled(record.metadata()) {
            LINES.lock().unwrap().push((
                thread::current().id(),
                format!("{} {} {}", record.level(), record.target(), record.args()),
            ));
        }
    }

    fn flush(&self) {}
}

pub struct Logs {
    from: usize,
}

impl Logs {
    pub fn lines_containing(&self, text: &str) -> Vec<String> {
        let current = thread::current().id();

        LINES.lock().unwrap()[self.from..]
            .iter()
            .filter(|(thread, line)| *thread == current && line.contains(text))
            .map(|(_, line)| line.clone())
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

pub fn ipv6_neighbour(host: u16) -> std::net::IpAddr {
    [0x2001, 0xdb8, 1, 2, 0, 0, 0, host].into()
}
