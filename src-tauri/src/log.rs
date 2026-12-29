//! Lightweight rotating file logger.
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

static LOG_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);
const MAX_BYTES: u64 = 512 * 1024;

pub fn init(dir: PathBuf) {
    let _ = fs::create_dir_all(&dir);
    let path = dir.join("maestro.log");
    *LOG_PATH.lock().unwrap() = Some(path);
}

pub fn log(msg: &str) {
    let path = LOG_PATH.lock().unwrap().clone();
    let Some(path) = path else {
        eprintln!("[maestro] {msg}");
        return;
    };
    if let Ok(meta) = fs::metadata(&path) {
        if meta.len() > MAX_BYTES {
            let old = path.with_extension("log.1");
            let _ = fs::rename(&path, old);
        }
    }
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{ms} {msg}");
    }
}
