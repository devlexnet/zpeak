//! Finds on-device models: bundled resources first, then the app data folder
//! (Downloaded models), then the repo's `models/` in debug builds.

use std::path::PathBuf;

use tauri::{AppHandle, Manager};

pub fn locate(app: &AppHandle, model_dir: &str) -> Option<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(dir) = app.path().resource_dir() {
        roots.push(dir.join("models"));
    }
    if let Ok(dir) = app.path().app_data_dir() {
        roots.push(dir.join("models"));
    }
    if cfg!(debug_assertions) {
        roots.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("models"));
    }
    roots.into_iter().find(|root| root.join(model_dir).is_dir())
}
