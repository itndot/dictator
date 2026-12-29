//! File log with rotation (two files, at most 1 MB in total). Never receives dictated text.
use std::io::Write;
use std::sync::Mutex;

const MAX: u64 = 512 * 1024;

struct Logger { file: Mutex<Option<std::fs::File>>, path: std::path::PathBuf, stderr: bool }

impl log::Log for Logger {
    fn enabled(&self, m: &log::Metadata) -> bool { m.level() <= log::Level::Info && m.target().starts_with("dictator") }
    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) { return; }
        let line = format!("{} {:5} {}\n", stamp(), r.level(), r.args());
        if self.stderr { eprint!("{line}"); }
        let mut g = self.file.lock().unwrap();
        if let Some(f) = g.as_mut() {
            if f.metadata().map(|m| m.len() > MAX).unwrap_or(false) {
                let _ = std::fs::rename(&self.path, self.path.with_extension("log.1"));
                if let Ok(nf) = std::fs::OpenOptions::new().create(true).append(true).open(&self.path) { *f = nf; }
            }
            let _ = f.write_all(line.as_bytes());
        }
    }
    fn flush(&self) {}
}

fn stamp() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (h, m, sec) = ((s / 3600) % 24, (s / 60) % 60, s % 60);
    format!("{} {:02}:{:02}:{:02}Z", s / 86400, h, m, sec)
}

pub fn init(stderr: bool) {
    let path = crate::settings::log_path();
    let _ = std::fs::create_dir_all(path.parent().unwrap());
    let file = std::fs::OpenOptions::new().create(true).append(true).open(&path).ok();
    let l = Box::new(Logger { file: Mutex::new(file), path, stderr });
    if log::set_boxed_logger(l).is_ok() { log::set_max_level(log::LevelFilter::Info); }
}
