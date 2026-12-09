//! Loads a model on first use and drops it after a quiet spell, so idle
//! memory stays inside the ADR 0003 budget.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub struct Cached<T> {
    name: &'static str,
    slot: Mutex<Option<(Arc<T>, Instant)>>,
}

impl<T> Cached<T> {
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            slot: Mutex::new(None),
        }
    }

    pub fn get_or_load(&self, load: impl FnOnce() -> Result<T, String>) -> Result<Arc<T>, String> {
        let mut slot = self.slot.lock().unwrap();
        if let Some((model, used)) = slot.as_mut() {
            *used = Instant::now();
            return Ok(model.clone());
        }
        let started = Instant::now();
        let model = Arc::new(load()?);
        log::info!("{} loaded in {} ms", self.name, started.elapsed().as_millis());
        *slot = Some((model.clone(), Instant::now()));
        Ok(model)
    }

    /// Like `get_or_load`, but a loaded model that isn't `wanted` is dropped and `load` runs:
    /// Whisper, whose language is fixed when it loads, keeps one language at a time.
    pub fn get_or_load_where(
        &self,
        wanted: impl Fn(&T) -> bool,
        load: impl FnOnce() -> Result<T, String>,
    ) -> Result<Arc<T>, String> {
        {
            let mut slot = self.slot.lock().unwrap();
            if slot.as_ref().is_some_and(|(model, _)| !wanted(model)) {
                *slot = None;
            }
        }
        self.get_or_load(load)
    }

    pub fn unload_if_idle(&self, idle: Duration) {
        let mut slot = self.slot.lock().unwrap();
        if slot
            .as_ref()
            .is_some_and(|(model, used)| used.elapsed() > idle && Arc::strong_count(model) == 1)
        {
            *slot = None;
            log::info!("{} unloaded after {} min idle", self.name, idle.as_secs() / 60);
        }
    }
}
