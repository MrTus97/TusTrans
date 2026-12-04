//! TusTran: select text, press a hotkey (or just select it in auto
//! mode) and read the English/Japanese/Vietnamese translation in a popup.
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod app;
mod autoselect;
mod autostart;
mod capture;
mod clipboard;
mod config;
mod engines;
mod hotkey;
mod http;
mod icon;
mod langdetect;
mod languages;
mod logger;
mod ocr;
mod translator;
mod ui;
mod win32;

pub const APP_NAME: &str = "TusTran";

fn main() {
    std::panic::set_hook(Box::new(|info| {
        crate::log_error!("Panic: {info}");
    }));
    let autostart = std::env::args().any(|arg| arg == "--autostart");
    std::process::exit(app::run(autostart));
}
