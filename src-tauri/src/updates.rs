//! Signed button-driven updates modeled after Voxly (`tauri-plugin-updater`).
//! Without a signing key in `tauri.conf.json` the app does not install updates itself: it asks GitHub
//! for the latest version and opens its page when there is something newer.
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

const PAGE: &str = "https://github.com/shainykowfo/maestro/releases/latest";

/// Номер последнего выпуска. О человеке и компьютере в запросе ничего нет.
async fn latest(lang: &str) -> Result<String, String> {
    // без выбранного шифрования сборщик запроса роняет программу
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(12)).build().map_err(|e| e.to_string())?;
    let ask = client.get("https://api.github.com/repos/shainykowfo/maestro/releases/latest").header("User-Agent", "maestro");
    let text = ask.send().await.and_then(|r| r.error_for_status()).map_err(|e| e.to_string())?.text().await.map_err(|e| e.to_string())?;
    let tag = serde_json::from_str::<Value>(&text).ok().and_then(|v| v["tag_name"].as_str().map(|t| t.trim_start_matches('v').to_string()));
    tag.ok_or_else(|| crate::tr(lang, "GitHub не назвал версию", "GitHub did not report a version").into())
}

fn newer(a: &str, b: &str) -> bool {
    let parts = |v: &str| v.split('.').map(|n| n.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0)).collect::<Vec<u32>>();
    parts(a) > parts(b)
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
    let lang = app.state::<crate::Core>().settings.lock().unwrap().language.clone();
    if pubkey.trim().is_empty() {
        emit_update(&app, "checking", None, None);
        let now = app.package_info().version.to_string();
        return match latest(&lang).await {
            Ok(v) if newer(&v, &now) => {
                emit_update(&app, "available", Some(v.clone()), None);
                json!({ "ok": true, "state": "available", "version": v })
            }
            Ok(_) => {
                emit_update(&app, "none", Some(now), None);
                json!({ "ok": true, "state": "none" })
            }
            Err(e) => {
                emit_update(&app, "offline", None, None);
                json!({ "ok": false, "error": e })
            }
        };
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
        return match agents::desktop::open(std::path::Path::new(PAGE)) {
            Ok(()) => json!({ "ok": true, "state": "page" }),
            Err(e) => json!({ "ok": false, "error": e.to_string() }),
        };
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

#[cfg(test)]
mod tests {
    use super::{latest, newer};

    /// Настоящий запрос: cargo test -- --ignored
    #[tokio::test]
    #[ignore]
    async fn github_names_a_version() {
        let v = latest("ru").await.unwrap();
        assert!(newer(&v, "0.0.1"), "{v}");
    }

    #[test]
    fn versions_compare_by_numbers() {
        assert!(newer("0.10.0", "0.9.9") && newer("1.0.0", "0.3.0") && newer("0.3.1", "0.3.0"));
        assert!(!newer("0.3.0", "0.3.0") && !newer("0.2.9", "0.3.0") && !newer("", "0.3.0"));
    }
}
