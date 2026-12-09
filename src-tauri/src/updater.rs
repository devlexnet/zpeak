//! Updates (SPEC: Distribution): once a day, Zpeak asks GitHub for the latest release's
//! `latest.json`, and when a newer version is there, the Tray menu offers it. Choosing it
//! downloads the update, checks its signature against the public key in tauri.conf.json, replaces
//! the app and restarts it. Nothing happens until the owner has made the signing key: with no
//! public key the updater is not even loaded (docs/RELEASING.md).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use tauri::AppHandle;
use tauri::Manager;
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::indicator;
use crate::settings::Store;

/// After launch, so the first check doesn't compete with Setup or the first Hotkey.
const FIRST_CHECK: Duration = Duration::from_secs(60);
const CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

static LOADED: AtomicBool = AtomicBool::new(false);
static OFFERED: Mutex<Option<Update>> = Mutex::new(None);

/// Whether tauri.conf.json has the updater's public key.
pub fn configured(config: &tauri::Config) -> bool {
    config
        .plugins
        .0
        .get("updater")
        .and_then(|u| u.get("pubkey"))
        .and_then(|k| k.as_str())
        .is_some_and(|k| !k.trim().is_empty())
}

/// The updater plugin, when there is a public key to check updates against.
pub fn plugin<R: tauri::Runtime>(
    config: &tauri::Config,
) -> Option<tauri::plugin::TauriPlugin<R, tauri_plugin_updater::Config>> {
    if !configured(config) {
        return None;
    }
    LOADED.store(true, Ordering::Relaxed);
    Some(tauri_plugin_updater::Builder::new().build())
}

/// Checks now and then daily, while "Check for updates" is on. Builds from source never check.
pub fn start(app: &AppHandle) {
    if !LOADED.load(Ordering::Relaxed) {
        log::info!("Updates: no updater key in this build; not checking");
        return;
    }
    if cfg!(debug_assertions) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_CHECK);
        loop {
            let settings = app.state::<Store>().get();
            // Setup's last step asks about update checks: nothing goes out before it is answered.
            if !settings.set_up {
                std::thread::sleep(FIRST_CHECK);
                continue;
            }
            if settings.check_updates {
                tauri::async_runtime::block_on(check(&app));
            }
            std::thread::sleep(CHECK_EVERY);
        }
    });
}

async fn check(app: &AppHandle) {
    let updater = match app.updater() {
        Ok(u) => u,
        Err(err) => {
            log::error!("Updates: {err}");
            return;
        }
    };
    match updater.check().await {
        Ok(Some(update)) => {
            log::info!(
                "Updates: {} is available (running {})",
                update.version,
                update.current_version
            );
            let version = update.version.clone();
            let first = OFFERED.lock().unwrap().replace(update).is_none();
            crate::tray::offer_update(app, &version);
            if first {
                indicator::hint_for(
                    app,
                    &format!("Zpeak {version} is available: choose Update in the menu-bar menu"),
                    Duration::from_secs(6),
                );
            }
        }
        Ok(None) => log::info!("Updates: Zpeak is up to date"),
        // Offline, or GitHub unreachable: try again tomorrow, quietly.
        Err(err) => log::warn!("Updates: could not check ({err})"),
    }
}

/// The Tray's Update item: downloads, verifies and installs the offered update, then restarts.
pub fn install(app: &AppHandle) {
    let Some(update) = OFFERED.lock().unwrap().take() else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        indicator::hint(&app, &format!("Downloading Zpeak {}…", update.version));
        log::info!("Updates: installing {}", update.version);
        match update.download_and_install(|_, _| {}, || {}).await {
            Ok(()) => {
                log::info!("Updates: installed; restarting");
                app.restart();
            }
            Err(err) => {
                log::error!("Updates: install failed ({err})");
                indicator::hint_for(
                    &app,
                    "The update failed. Zpeak will offer it again tomorrow.",
                    Duration::from_secs(6),
                );
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::configured;

    fn config(plugins: serde_json::Value) -> tauri::Config {
        let mut config: tauri::Config =
            serde_json::from_str(include_str!("../tauri.conf.json")).expect("tauri.conf.json parses");
        config.plugins = serde_json::from_value(plugins).unwrap();
        config
    }

    #[test]
    fn needs_a_public_key() {
        assert!(!configured(&config(serde_json::json!({}))));
        assert!(!configured(&config(serde_json::json!({"updater": {"pubkey": " "}}))));
        assert!(configured(&config(
            serde_json::json!({"updater": {"pubkey": "dW50cnVzdGVk"}})
        )));
    }
}
