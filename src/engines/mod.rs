//! Translation engines.
//!
//! To add an engine (offline model, Claude API, Azure, a custom endpoint...):
//!   1. Create a module here with a type implementing `Engine`.
//!   2. Add an `EngineInfo` to `ENGINES` and a branch in `create`.
//! It then shows up in Settings. Options from config.json -> "engines" -> "<id>"
//! are passed to the constructor. Do not store secrets in config.json.

use std::sync::Arc;

use serde_json::Value;

pub mod google_free;

pub trait Engine: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    /// `source`/`target` are "en", "ja" or "vi" (`source` may be "auto").
    /// Runs on a worker thread, so it may block. Errors are shown to the user
    /// as-is, so write them in Vietnamese.
    fn translate(&self, text: &str, source: &str, target: &str) -> Result<String, String>;
}

pub struct EngineInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
}

pub const ENGINES: &[EngineInfo] = &[EngineInfo {
    id: google_free::ID,
    name: google_free::NAME,
    description: google_free::DESCRIPTION,
}];

pub fn info(id: &str) -> &'static EngineInfo {
    ENGINES.iter().find(|e| e.id == id).unwrap_or(&ENGINES[0])
}

pub fn create(id: &str, timeout_secs: u32, _options: &Value) -> Arc<dyn Engine> {
    match info(id).id {
        // New engines: add a branch here, e.g. "offline" => Arc::new(Offline::new(options)).
        _ => Arc::new(google_free::GoogleFree::new(timeout_secs)),
    }
}
