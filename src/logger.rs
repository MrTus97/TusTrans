//! Minimal file logger: %APPDATA%\TusTran\tustran.log, rotated at
//! 512 KB. Never logs selected or translated text, only sizes and errors.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::sync::Mutex;

use crate::win32::{GetLocalTime, SYSTEMTIME};

static LOCK: Mutex<()> = Mutex::new(());
const MAX_BYTES: u64 = 512_000;

pub fn log(level: &str, args: std::fmt::Arguments) {
    if cfg!(test) {
        return;
    }
    let dir = crate::config::app_data_dir();
    let path = dir.join("tustran.log");
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _ = fs::create_dir_all(&dir);
    if fs::metadata(&path).map(|m| m.len() > MAX_BYTES).unwrap_or(false) {
        let _ = fs::rename(&path, dir.join("tustran.log.1"));
    }
    let mut t = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut t) };
    let thread = std::thread::current();
    let name = thread.name().unwrap_or("worker");
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(
            f,
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02},{:03} {level} {name}: {args}",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
        );
    }
}

#[macro_export]
macro_rules! log_info {
    ($($arg:tt)*) => { $crate::logger::log("INFO", format_args!($($arg)*)) };
}

#[macro_export]
macro_rules! log_warn {
    ($($arg:tt)*) => { $crate::logger::log("WARNING", format_args!($($arg)*)) };
}

#[macro_export]
macro_rules! log_error {
    ($($arg:tt)*) => { $crate::logger::log("ERROR", format_args!($($arg)*)) };
}
