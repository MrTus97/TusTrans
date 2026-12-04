//! User settings in %APPDATA%\TusTran\config.json, or next to the exe in
//! portable mode. Unknown keys from older versions are ignored. Each field is
//! validated on its own: one bad value falls back to its default without
//! discarding the rest.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde_json::{json, Map, Value};

use crate::languages::Lang;

pub const DEFAULT_HOTKEY: &str = "Alt+F1";
pub const DEFAULT_TOGGLE_HOTKEY: &str = "Alt+F12";
pub const DEFAULT_OCR_HOTKEY: &str = "Alt+F2";

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub hotkey: String,
    /// Switches auto mode on/off. "" = no hotkey (tray menu only).
    pub toggle_hotkey: String,
    /// Select a screen region and translate the text in it (OCR). "" = no hotkey.
    pub ocr_hotkey: String,
    /// tesseract.exe (or its folder) for Vietnamese OCR; "" = search the usual places.
    pub tesseract_path: String,
    /// None = detect from the text.
    pub source_lang: Option<Lang>,
    pub target_lang: Lang,
    /// Used when the text is already in target_lang.
    pub fallback_target_lang: Lang,
    /// Auto mode: translate as soon as text is selected with the mouse.
    pub auto_translate: bool,
    pub engine: String,
    pub request_timeout: u32,
    pub restore_clipboard: bool,
    pub close_on_focus_out: bool,
    pub font_size: u32,
    pub popup_width: u32,
    /// Per-engine options keyed by engine id (endpoint, model...). Not for secrets.
    pub engines: Map<String, Value>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            hotkey: DEFAULT_HOTKEY.into(),
            toggle_hotkey: DEFAULT_TOGGLE_HOTKEY.into(),
            ocr_hotkey: DEFAULT_OCR_HOTKEY.into(),
            tesseract_path: String::new(),
            source_lang: None,
            target_lang: Lang::Vi,
            fallback_target_lang: Lang::Ja,
            auto_translate: false,
            engine: "google_free".into(),
            request_timeout: 8,
            restore_clipboard: true,
            close_on_focus_out: true,
            font_size: 11,
            popup_width: 480,
            engines: Map::new(),
        }
    }
}

/// Folder for config.json and the log.
///
/// Portable mode: when a config.json sits next to the exe, that folder is used,
/// so copying the folder to another machine carries the settings along.
/// Otherwise %APPDATA%\TusTran.
pub fn app_data_dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let exe_dir = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf));
        exe_dir.and_then(|dir| portable_dir(&dir)).unwrap_or_else(|| {
            let base = std::env::var_os("APPDATA")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .unwrap_or_default();
            PathBuf::from(base).join("TusTran")
        })
    })
    .clone()
}

/// `exe_dir` if it holds a config.json (portable mode).
pub fn portable_dir(exe_dir: &Path) -> Option<PathBuf> {
    exe_dir.join("config.json").is_file().then(|| exe_dir.to_path_buf())
}

pub fn is_portable() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| app_data_dir() == dir))
        .unwrap_or(false)
}

pub fn default_config_path() -> PathBuf {
    app_data_dir().join("config.json")
}

impl Config {
    pub fn load(path: &Path) -> Config {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) => {
                if e.kind() != std::io::ErrorKind::NotFound {
                    crate::log_warn!("Cannot read config {}: {e}", path.display());
                }
                return Config::default();
            }
        };
        // Older Notepad versions save UTF-8 with a BOM, which JSON parsers reject.
        match serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) {
            Ok(Value::Object(map)) => Config::from_map(&map),
            Ok(_) => Config::default(),
            Err(e) => {
                crate::log_warn!("Invalid config {}: {e}", path.display());
                Config::default()
            }
        }
    }

    fn from_map(m: &Map<String, Value>) -> Config {
        let d = Config::default();
        let string = |key: &str| m.get(key).and_then(Value::as_str).map(str::to_string);
        let boolean = |key: &str, default: bool| m.get(key).and_then(Value::as_bool).unwrap_or(default);
        let number = |key: &str, lo: u32, hi: u32, default: u32| {
            m.get(key)
                .and_then(Value::as_f64)
                .map(|v| v.clamp(lo as f64, hi as f64) as u32)
                .unwrap_or(default)
        };
        let lang = |key: &str, default: Lang| string(key).and_then(|c| Lang::from_code(&c)).unwrap_or(default);

        Config {
            hotkey: string("hotkey").filter(|s| !s.trim().is_empty()).unwrap_or(d.hotkey),
            toggle_hotkey: string("toggle_hotkey").unwrap_or(d.toggle_hotkey),
            ocr_hotkey: string("ocr_hotkey").unwrap_or(d.ocr_hotkey),
            tesseract_path: string("tesseract_path").unwrap_or(d.tesseract_path),
            source_lang: match string("source_lang").as_deref() {
                Some(code) => Lang::from_code(code),
                None => d.source_lang,
            },
            target_lang: lang("target_lang", d.target_lang),
            fallback_target_lang: lang("fallback_target_lang", d.fallback_target_lang),
            auto_translate: boolean("auto_translate", d.auto_translate),
            engine: string("engine").filter(|s| !s.is_empty()).unwrap_or(d.engine),
            request_timeout: number("request_timeout", 2, 60, d.request_timeout),
            restore_clipboard: boolean("restore_clipboard", d.restore_clipboard),
            close_on_focus_out: boolean("close_on_focus_out", d.close_on_focus_out),
            font_size: number("font_size", 8, 24, d.font_size),
            popup_width: number("popup_width", 320, 1200, d.popup_width),
            engines: m.get("engines").and_then(Value::as_object).cloned().unwrap_or_default(),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "hotkey": self.hotkey,
            "toggle_hotkey": self.toggle_hotkey,
            "ocr_hotkey": self.ocr_hotkey,
            "tesseract_path": self.tesseract_path,
            "source_lang": self.source_lang.map_or("auto", Lang::code),
            "target_lang": self.target_lang.code(),
            "fallback_target_lang": self.fallback_target_lang.code(),
            "auto_translate": self.auto_translate,
            "engine": self.engine,
            "request_timeout": self.request_timeout,
            "restore_clipboard": self.restore_clipboard,
            "close_on_focus_out": self.close_on_focus_out,
            "font_size": self.font_size,
            "popup_width": self.popup_width,
            "engines": self.engines,
        })
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("tmp");
        let text = serde_json::to_string_pretty(&self.to_json()).map_err(std::io::Error::other)?;
        fs::write(&tmp, text)?;
        fs::rename(&tmp, path)
    }

    /// Options for the configured engine (empty object if none).
    pub fn engine_options(&self) -> Value {
        self.engines.get(&self.engine).cloned().unwrap_or_else(|| json!({}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tustran-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    #[test]
    fn round_trip() {
        let path = temp_file("round_trip.json");
        let cfg = Config {
            hotkey: "Ctrl+Alt+T".into(),
            toggle_hotkey: String::new(),
            ocr_hotkey: "Ctrl+Alt+O".into(),
            tesseract_path: r"D:\Tools\Tesseract-OCR".into(),
            target_lang: Lang::En,
            auto_translate: true,
            ..Config::default()
        };
        cfg.save(&path).unwrap();
        assert_eq!(Config::load(&path), cfg);
    }

    #[test]
    fn invalid_values_fall_back_one_by_one() {
        let path = temp_file("invalid.json");
        fs::write(
            &path,
            r#"{"source_lang": "fr", "target_lang": 3, "font_size": 99, "auto_translate": "yes",
                "toggle_hotkey": 5, "auto_modifier": "Alt", "request_timeout": true, "unknown": 1,
                "popup_width": 600}"#,
        )
        .unwrap();
        let cfg = Config::load(&path);
        let d = Config::default();
        assert_eq!(cfg.source_lang, None); // "fr" is not supported -> auto
        assert_eq!(cfg.target_lang, d.target_lang);
        assert_eq!(cfg.font_size, 24);
        assert!(!cfg.auto_translate);
        assert_eq!(cfg.toggle_hotkey, DEFAULT_TOGGLE_HOTKEY);
        assert_eq!(cfg.request_timeout, d.request_timeout);
        assert_eq!(cfg.popup_width, 600); // valid values are kept
    }

    #[test]
    fn missing_or_broken_file_gives_defaults() {
        assert_eq!(Config::load(&temp_file("missing.json")), Config::default());
        let broken = temp_file("broken.json");
        fs::write(&broken, "{not json").unwrap();
        assert_eq!(Config::load(&broken), Config::default());
    }

    #[test]
    fn accepts_utf8_bom() {
        let path = temp_file("bom.json");
        fs::write(&path, "\u{feff}{\"font_size\": 14}").unwrap();
        assert_eq!(Config::load(&path).font_size, 14);
    }

    #[test]
    fn portable_mode_needs_config_next_to_exe() {
        let dir = std::env::temp_dir().join(format!("tustran-portable-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let _ = fs::remove_file(dir.join("config.json"));
        assert_eq!(portable_dir(&dir), None);
        fs::write(dir.join("config.json"), "{}").unwrap();
        assert_eq!(portable_dir(&dir), Some(dir.clone()));
        assert_eq!(Config::load(&dir.join("config.json")), Config::default());
    }

    #[test]
    fn reads_older_version_file() {
        // Written by the first (Python) version: has a retired key, lacks toggle_hotkey.
        let path = temp_file("older.json");
        fs::write(
            &path,
            r#"{"hotkey": "Alt+F1", "source_lang": "auto", "target_lang": "vi",
                "fallback_target_lang": "ja", "auto_translate": true, "auto_modifier": "Alt",
                "engine": "google_free", "request_timeout": 8, "restore_clipboard": true,
                "close_on_focus_out": true, "font_size": 11, "popup_width": 480, "engines": {}}"#,
        )
        .unwrap();
        let cfg = Config::load(&path);
        assert!(cfg.auto_translate);
        assert_eq!(cfg.source_lang, None);
        assert_eq!(cfg.toggle_hotkey, DEFAULT_TOGGLE_HOTKEY);
        assert_eq!(cfg.ocr_hotkey, DEFAULT_OCR_HOTKEY); // added later: gets the default
        assert_eq!(cfg.tesseract_path, "");
    }
}
