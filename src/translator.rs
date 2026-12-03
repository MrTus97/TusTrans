//! Runs translations on worker threads and posts the results to the UI thread.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::app;
use crate::config::Config;
use crate::engines::{self, Engine};
use crate::languages::Lang;

const CACHE_SIZE: usize = 300;

#[derive(Clone, Debug, Default)]
pub struct Outcome {
    pub ok: bool,
    pub text: String,
    pub error: String,
    pub engine_name: String,
    pub elapsed: f64,
    pub cached: bool,
}

/// Recent translations, so switching languages back and forth is instant.
#[derive(Default)]
struct Cache {
    items: VecDeque<(String, String)>,
}

impl Cache {
    fn get(&mut self, key: &str) -> Option<String> {
        let pos = self.items.iter().position(|(k, _)| k == key)?;
        let item = self.items.remove(pos)?;
        let value = item.1.clone();
        self.items.push_back(item);
        Some(value)
    }

    fn put(&mut self, key: String, value: String) {
        self.items.retain(|(k, _)| *k != key);
        self.items.push_back((key, value));
        while self.items.len() > CACHE_SIZE {
            self.items.pop_front();
        }
    }
}

pub struct TranslationService {
    engine: RefCell<Arc<dyn Engine>>,
    cache: Arc<Mutex<Cache>>,
    next_id: Cell<u64>,
}

impl TranslationService {
    pub fn new(config: &Config) -> TranslationService {
        TranslationService {
            engine: RefCell::new(Self::make_engine(config)),
            cache: Arc::default(),
            next_id: Cell::new(0),
        }
    }

    fn make_engine(config: &Config) -> Arc<dyn Engine> {
        engines::create(&config.engine, config.request_timeout, &config.engine_options())
    }

    pub fn reload(&self, config: &Config) {
        *self.engine.borrow_mut() = Self::make_engine(config);
        self.cache.lock().unwrap_or_else(|e| e.into_inner()).items.clear();
    }

    /// Starts a translation. The result always arrives later, as a posted
    /// WM_APP_TRANSLATED carrying the returned id (never before this returns).
    pub fn request(&self, text: &str, source: Lang, target: Lang) -> u64 {
        let id = self.next_id.get() + 1;
        self.next_id.set(id);
        let engine = self.engine.borrow().clone();
        let key = format!("{}\u{1}{}\u{1}{}\u{1}{text}", engine.id(), source.code(), target.code());

        let cached = self.cache.lock().unwrap_or_else(|e| e.into_inner()).get(&key);
        if let Some(text) = cached {
            let outcome = Outcome { ok: true, text, engine_name: engine.name().into(), cached: true, ..Outcome::default() };
            app::post_translated(id, outcome);
            return id;
        }

        let cache = self.cache.clone();
        let text = text.to_string();
        let spawned = std::thread::Builder::new().name("translate".into()).spawn(move || {
            let started = Instant::now();
            let outcome = match engine.translate(&text, source.code(), target.code()) {
                Ok(result) => {
                    let elapsed = started.elapsed().as_secs_f64();
                    crate::log_info!(
                        "{} {}->{}: {} chars in {elapsed:.2}s",
                        engine.id(),
                        source.code(),
                        target.code(),
                        text.chars().count()
                    );
                    cache.lock().unwrap_or_else(|e| e.into_inner()).put(key, result.clone());
                    Outcome { ok: true, text: result, engine_name: engine.name().into(), elapsed, ..Outcome::default() }
                }
                Err(error) => {
                    crate::log_warn!("{} failed ({}->{}): {error}", engine.id(), source.code(), target.code());
                    Outcome { ok: false, error, engine_name: engine.name().into(), ..Outcome::default() }
                }
            };
            app::post_translated(id, outcome);
        });
        if spawned.is_err() {
            let outcome = Outcome { error: "Không tạo được luồng dịch.".into(), ..Outcome::default() };
            app::post_translated(id, outcome);
        }
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_keeps_most_recent() {
        let mut cache = Cache::default();
        for i in 0..(CACHE_SIZE + 10) {
            cache.put(format!("k{i}"), format!("v{i}"));
        }
        assert_eq!(cache.items.len(), CACHE_SIZE);
        assert_eq!(cache.get("k0"), None);
        assert_eq!(cache.get(&format!("k{}", CACHE_SIZE + 9)).as_deref(), Some(&*format!("v{}", CACHE_SIZE + 9)));
    }
}
