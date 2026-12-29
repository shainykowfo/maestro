//! Signed button-driven updates modeled after Voxly (`tauri-plugin-updater`).
//! Without a signing key in `tauri.conf.json` the app does not update itself: the button opens the releases page.
use serde_json::{json, Value};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

pub struct Updates {
    ready: Mutex<Option<(Update, Vec<u8>)>>,
    state: Mutex<&'static str>,
    version: Mutex<Option<String>>,
}

impl Updates {
    pub fn init(app: &AppHandle) {
        app.manage(Updates {
            ready: Mutex::new(None),
            state: Mutex::new("none"),
            version: Mutex::new(None),
        });
    }

    pub fn event_snapshot(&self) -> Value {
        let st = *self.state.lock().unwrap();
        let ver = self.version.lock().unwrap().clone();
        let mut obj = json!({ "type": "update", "state": st });
        if let Some(v) = ver {
            obj["version"] = Value::String(v);
        }
        obj
    }
}

fn emit_update(app: &AppHandle, state: &'static str, version: Option<String>, progress: Option<f64>) {
    {
        let u = app.state::<Updates>();
        *u.state.lock().unwrap() = state;
        *u.version.lock().unwrap() = version.clone();
    }
    let mut obj = json!({ "type": "update", "state": state });
    if let Some(v) = version {
        obj["version"] = Value::String(v);
    }
    if let Some(p) = progress {
        obj["progress"] = json!(p);
    }
    crate::emit_maestro(app, obj);
}

pub async fn check(app: AppHandle) -> Value {
    let pubkey = app
        .config()
        .plugins
        .0
        .get("updater")
        .and_then(|v| v.get("pubkey"))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if pubkey.trim().is_empty() {
        emit_update(&app, "none", None, None);
        // Без ключа подписи программа сама не обновляется: показываем страницу с выпусками.
        let _ = agents::desktop::open(std::path::Path::new("https://github.com/shainykowfo/maestro/releases/latest"));
        return json!({ "ok": true, "state": "none" });
    }
    let update = match app.updater().and_then(|u| Ok(u)) {
        Ok(u) => match u.check().await {
            Ok(Some(up)) => up,
            Ok(None) => {
                emit_update(&app, "none", None, None);
                return json!({ "ok": true, "state": "none" });
            }
            Err(e) => {
                emit_update(&app, "failed", None, None);
                return json!({ "ok": false, "error": e.to_string() });
            }
        },
        Err(e) => {
            emit_update(&app, "failed", None, None);
            return json!({ "ok": false, "error": e.to_string() });
        }
    };

    let version = update.version.clone();
    emit_update(&app, "available", Some(version.clone()), None);
    emit_update(&app, "downloading", Some(version.clone()), Some(0.0));

    let app_prog = app.clone();
    let ver_prog = version.clone();
    let mut downloaded: u64 = 0;
    match update
        .download(
            move |chunk, total| {
                downloaded += chunk as u64;
                if let Some(tot) = total.filter(|&t| t > 0) {
                    emit_update(&app_prog, "downloading", Some(ver_prog.clone()), Some((downloaded as f64 / tot as f64).min(1.0)));
                }
            },
            || {},
        )
        .await
    {
        Ok(bytes) => {
            *app.state::<Updates>().ready.lock().unwrap() = Some((update, bytes));
            emit_update(&app, "ready", Some(version.clone()), Some(1.0));
            json!({ "ok": true, "state": "ready", "version": version })
        }
        Err(e) => {
            emit_update(&app, "failed", Some(version), None);
            json!({ "ok": false, "error": e.to_string() })
        }
    }
}

pub fn install(app: &AppHandle) -> Value {
    let maybe = app.state::<Updates>().ready.lock().unwrap().take();
    let Some((update, bytes)) = maybe else {
        return json!({ "ok": false, "error": "Нет скачанного обновления" });
    };
    match update.restart_after_install(true).install(bytes) {
        Ok(()) => {
            app.restart();
        }
        Err(e) => {
            emit_update(app, "failed", None, None);
            json!({ "ok": false, "error": e.to_string() })
        }
    }
}
