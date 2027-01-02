//! Maestro core runtime: window, tray, media, audio bands, HUD, shelf, settings, updater, AgentsPort.
mod agents_port;
mod audio_dsp;
mod colors;
mod log;
#[cfg(target_os = "macos")]
#[path = "mac/mod.rs"]
pub mod platform;
#[cfg(windows)]
#[path = "win/mod.rs"]
pub mod platform;
mod settings;
mod shape;
mod files;
mod shelf;
mod tools;
mod updates;

use agents_port::{Config as AgentsConfig, Hub};
use serde_json::{json, Value};
use settings::Settings;
use shape::IslandShape;
use shelf::Shelf;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub struct Core {
    pub dir: PathBuf,
    pub settings: Mutex<Settings>,
    pub shelf: Mutex<Shelf>,
    pub shape: Mutex<IslandShape>,
    pub shown: Mutex<bool>,
    pub hidden_by_user: Mutex<bool>,
    pub scale: Mutex<f64>,
    pub agents: Hub,
    pub autostart_item: Mutex<Option<CheckMenuItem<tauri::Wry>>>,
    pub(crate) tray_items: Mutex<Option<TrayItems>>,
}

struct TrayItems {
    studio: MenuItem<tauri::Wry>,
    settings: MenuItem<tauri::Wry>,
    toggle: MenuItem<tauri::Wry>,
    autostart: CheckMenuItem<tauri::Wry>,
    restart: MenuItem<tauri::Wry>,
    quit: MenuItem<tauri::Wry>,
}

pub(crate) fn tr<'a>(lang: &str, ru: &'a str, en: &'a str) -> &'a str {
    if lang == "en" { en } else { ru }
}

pub fn emit_maestro(app: &AppHandle, payload: Value) {
    let _ = app.emit("maestro", payload);
}

fn overlay_hwnd(win: &WebviewWindow) -> Option<isize> {
    #[cfg(windows)]
    {
        win.hwnd().ok().map(|h| h.0 as isize)
    }
    #[cfg(target_os = "macos")]
    {
        win.ns_window().ok().map(|p| p as isize)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = win;
        None
    }
}

fn apply_window_position(app: &AppHandle) {
    let Some(win) = app.get_webview_window("island") else {
        return;
    };
    let Some(hwnd) = overlay_hwnd(&win) else {
        return;
    };
    let screen_mode = app.state::<Core>().settings.lock().unwrap().screen.clone();
    let scale_hint = win.scale_factor().unwrap_or(1.0);
    let m = platform::window::position_overlay(hwnd, &screen_mode, scale_hint);
    *app.state::<Core>().scale.lock().unwrap() = m.scale;
    let shown = *app.state::<Core>().shown.lock().unwrap();
    emit_maestro(app, window_event(shown, m.scale, &m));
}

/// Windows меняет экран и масштаб по шагам, и окно после нас ещё раз меняет размер.
/// Когда всё уляжется, ставим остров на место снова.
#[cfg(windows)]
fn settle_window_position(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        for wait in [250, 1250] {
            std::thread::sleep(std::time::Duration::from_millis(wait));
            let shown = *app.state::<Core>().shown.lock().unwrap();
            if shown {
                apply_window_position(&app);
            }
        }
    });
}

/// Остров на экране: размер экрана и, на MacBook, вырез камеры, из которого остров растёт.
fn window_event(shown: bool, scale: f64, m: &platform::window::MonitorMetrics) -> Value {
    #[allow(unused_mut)]
    let mut event = json!({
        "type": "window",
        "state": if shown { "shown" } else { "hidden" },
        "scale": scale,
        "screen": {
            "w": (m.w as f64 / scale).round() as i32,
            "h": (m.h as f64 / scale).round() as i32
        }
    });
    #[cfg(target_os = "macos")]
    if m.notch.1 > 0.0 {
        event["notch"] = json!({ "w": m.notch.0, "h": m.notch.1 });
    }
    event
}

fn set_island_visible(app: &AppHandle, visible: bool) {
    let core = app.state::<Core>();
    let prev = {
        let mut s = core.shown.lock().unwrap();
        let p = *s;
        *s = visible;
        p
    };
    if let Some(win) = app.get_webview_window("island") {
        if let Some(hwnd) = overlay_hwnd(&win) {
            if visible {
                platform::window::show_noactivate(hwnd);
            } else {
                platform::window::hide(hwnd);
            }
        }
    }
    platform::audio::set_visible(visible);
    platform::levels::set_shown(visible);
    if prev != visible {
        let scale = *core.scale.lock().unwrap();
        let screen_mode = core.settings.lock().unwrap().screen.clone();
        let m = platform::window::target_monitor_metrics(&screen_mode, scale);
        emit_maestro(app, window_event(visible, scale, &m));
    }
}

fn toggle_island_by_user(app: &AppHandle) {
    let next_hidden = {
        let core = app.state::<Core>();
        let mut h = core.hidden_by_user.lock().unwrap();
        *h = !*h;
        *h
    };
    set_island_visible(app, !next_hidden);
    // пока остров был скрыт, экран мог смениться
    if !next_hidden {
        apply_window_position(app);
    }
}

/// Занимает клавиши из настроек; о занятых другой программой говорит в острове.
fn register_hotkeys(app: &AppHandle) -> Option<String> {
    let (toggle, allow, deny, lang) = {
        let core = app.state::<Core>();
        let s = core.settings.lock().unwrap();
        (s.hotkey_toggle.clone(), s.hotkey_allow.clone(), s.hotkey_deny.clone(), s.language.clone())
    };
    let answer = |what: &'static str| {
        let app = app.clone();
        Box::new(move || emit_maestro(&app, json!({ "type": "hotkey", "action": what }))) as platform::hotkey::Press
    };
    let handle = app.clone();
    let failed = platform::hotkey::register(vec![
        (toggle, Box::new(move || toggle_island_by_user(&handle))),
        (allow, answer("allow")),
        (deny, answer("deny")),
    ], &lang);
    if failed.is_empty() {
        return None;
    }
    let text = failed.join(". ");
    log::log(&format!("hotkeys: {text}"));
    emit_maestro(
        app,
        json!({ "type": "error", "text": text, "action": { "label": tr(&lang, "Открыть настройки", "Open settings"), "cmd": "openSettings" } }),
    );
    Some(text)
}

/// Настройки для интерфейса; подключение к Claude Code берём из самих настроек Claude, а не из памяти.
fn settings_value(core: &Core) -> Value {
    let mut v = core.settings.lock().unwrap().to_contract_value();
    v["claudeConnected"] = json!(core.agents.claude_connected());
    v
}

fn emit_settings(app: &AppHandle) {
    emit_maestro(app, json!({ "type": "settings", "value": settings_value(&app.state::<Core>()) }));
}

fn update_tray_language(app: &AppHandle) {
    let lang = app.state::<Core>().settings.lock().unwrap().language.clone();
    let core = app.state::<Core>();
    let tray = core.tray_items.lock().unwrap();
    if let Some(t) = tray.as_ref() {
        let _ = t.studio.set_text(tr(&lang, "Открыть студию", "Open studio"));
        let _ = t.settings.set_text(tr(&lang, "Настройки", "Settings"));
        let _ = t.toggle.set_text(tr(&lang, "Показать / скрыть остров", "Show / hide the island"));
        let _ = t.autostart.set_text(tr(&lang, "Автозапуск", "Autostart"));
        let _ = t.restart.set_text(tr(&lang, "Перезапустить", "Restart"));
        let _ = t.quit.set_text(tr(&lang, "Выход", "Quit"));
    }
}

fn open_settings(app: &AppHandle, section: Option<&str>) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.unminimize();
        let _ = w.show();
        return w.set_focus().map_err(|e| e.to_string());
    }
    let page = match section {
        Some(s) if s.chars().all(|c| c.is_ascii_alphanumeric()) => format!("settings.html#{s}"),
        _ => "settings.html".into(),
    };
    let win = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App(page.into()));
    // У окон с общей папкой WebView2 доводы запуска обязаны совпадать, иначе второе не откроется.
    #[cfg(windows)]
    let win = match app.config().app.windows.first().and_then(|w| w.additional_browser_args.clone()) {
        Some(args) => win.additional_browser_args(&args),
        None => win,
    };
    win.title("Maestro")
        .theme(Some(tauri::Theme::Dark))
        .background_color(tauri::window::Color(11, 11, 14, 255))
        .inner_size(860.0, 620.0)
        .min_inner_size(640.0, 480.0)
        .center()
        .build()
        .map(|w| {
            if let Some(h) = overlay_hwnd(&w) {
                platform::window::dark_caption(h, 0x0E0E12);
            }
        })
        .map_err(|e| e.to_string())
}

/// Большое окно: вся студия, итог дня и карточки чатов.
fn open_studio(app: &AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("studio") {
        let _ = w.unminimize();
        let _ = w.show();
        return w.set_focus().map_err(|e| e.to_string());
    }
    let win = WebviewWindowBuilder::new(app, "studio", WebviewUrl::App("studio.html".into()));
    #[cfg(windows)]
    let win = match app.config().app.windows.first().and_then(|w| w.additional_browser_args.clone()) {
        Some(args) => win.additional_browser_args(&args),
        None => win,
    };
    win.title("Maestro")
        .inner_size(1180.0, 740.0)
        .min_inner_size(960.0, 620.0)
        .theme(Some(tauri::Theme::Dark))
        .background_color(tauri::window::Color(14, 14, 18, 255))
        .center()
        .build()
        .map(|w| {
            if let Some(h) = overlay_hwnd(&w) {
                platform::window::dark_caption(h, 0x0E0E12);
            }
        })
        .map_err(|e| e.to_string())
}

/// Действие с файлами полки: новый файл ложится рядом с исходным и сразу на полку.
fn make_files(app: &AppHandle, what: &str, ids: &[String]) -> Value {
    let core = app.state::<Core>();
    let lang = core.settings.lock().unwrap().language.clone();
    let paths = core.shelf.lock().unwrap().paths(ids, what != "zip");
    if paths.is_empty() {
        return json!({ "ok": false, "error": if lang == "en" { "No pictures here" } else { "Здесь нет картинок" } });
    }
    let made: Result<Vec<PathBuf>, String> = match what {
        "small" => paths.iter().map(|p| files::to_small(p, &lang)).collect(),
        "jpg" => paths.iter().map(|p| files::to_jpg(p)).collect(),
        "pdf" => files::to_pdf(&paths, &lang).map(|p| vec![p]),
        "zip" => files::to_zip(&paths, &lang).map(|p| vec![p]),
        _ => Err(what.into()),
    };
    match made {
        Ok(list) => {
            let names: Vec<String> = list.iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).collect();
            let snap = {
                let mut shelf = core.shelf.lock().unwrap();
                shelf.add_paths(list.iter().map(|p| p.to_string_lossy().into_owned()).collect());
                shelf.snapshot_event()
            };
            emit_maestro(app, snap);
            json!({ "ok": true, "names": names })
        }
        Err(e) => json!({ "ok": false, "error": e }),
    }
}

fn emit_all_snapshots(app: &AppHandle) {
    let core = app.state::<Core>();
    let settings_val = settings_value(&core);
    let shelf_val = core.shelf.lock().unwrap().snapshot_event();
    let scale = *core.scale.lock().unwrap();
    let shown = *core.shown.lock().unwrap();
    let screen_mode = core.settings.lock().unwrap().screen.clone();
    let m = platform::window::target_monitor_metrics(&screen_mode, scale);

    emit_maestro(app, json!({ "type": "settings", "value": settings_val }));
    emit_maestro(app, shelf_val);
    emit_maestro(app, platform::media::last_snapshot());
    emit_maestro(app, window_event(shown, scale, &m));
    emit_maestro(app, app.state::<updates::Updates>().event_snapshot());
}

#[tauri::command]
async fn cmd(app: AppHandle, name: String, args: Option<Value>) -> Value {
    let args = args.unwrap_or_else(|| json!({}));
    let lang = app.state::<Core>().settings.lock().unwrap().language.clone();

    if agents_port::is_agent_command(&name) {
        let answer = app.state::<Core>().agents.command(&name, args);
        if name.starts_with("claude.") {
            emit_settings(&app);
        }
        return answer;
    }

    match name.as_str() {
        "ready" => {
            emit_all_snapshots(&app);
            app.state::<Core>().agents.command("ready", json!({}));
            json!({ "ok": true })
        }
        "shape" => {
            let w = args.get("w").and_then(|v| v.as_f64()).unwrap_or(180.0);
            let h = args.get("h").and_then(|v| v.as_f64()).unwrap_or(36.0);
            let r = args.get("r").and_then(|v| v.as_f64()).unwrap_or(18.0);
            let sh = IslandShape { w, h, r };
            *app.state::<Core>().shape.lock().unwrap() = sh;
            json!({ "ok": true })
        }
        "mode" => {
            let open = args
                .get("open")
                .and_then(|v| v.as_str())
                .map(|s| s == "open")
                .unwrap_or(false);
            if let Some(win) = app.get_webview_window("island") {
                if let Some(hwnd) = overlay_hwnd(&win) {
                    platform::window::set_mode_focus(hwnd, open);
                }
            }
            json!({ "ok": true })
        }
        "bands" => {
            let on = args.get("on").and_then(|v| v.as_bool()).unwrap_or(false);
            platform::audio::set_wanted(on);
            json!({ "ok": true })
        }
        "media.toggle" | "media.next" | "media.prev" | "media.seek" | "media.volume"
        | "media.select" => platform::media::handle_command(&name, &args, &lang),
        "shelf.add" => {
            let paths: Vec<String> = args
                .get("paths")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            let snap = {
                let core = app.state::<Core>();
                let mut shelf = core.shelf.lock().unwrap();
                shelf.add_paths(paths);
                shelf.snapshot_event()
            };
            emit_maestro(&app, snap);
            json!({ "ok": true })
        }
        "shelf.remove" => {
            let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let (removed, snap) = {
                let core = app.state::<Core>();
                let mut shelf = core.shelf.lock().unwrap();
                let r = shelf.remove(id);
                (r, shelf.snapshot_event())
            };
            emit_maestro(&app, snap);
            json!({ "ok": removed })
        }
        "shelf.make" => {
            let what = args["what"].as_str().unwrap_or("").to_string();
            let ids: Vec<String> = args["ids"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect();
            tauri::async_runtime::spawn_blocking(move || make_files(&app, &what, &ids))
                .await
                .unwrap_or_else(|e| json!({ "ok": false, "error": e.to_string() }))
        }
        "shelf.copy" => {
            let ids: Vec<String> = args["id"].as_str().map(str::to_string).into_iter().collect();
            let paths = app.state::<Core>().shelf.lock().unwrap().paths(&ids, false);
            let paths: Vec<String> = paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
            match platform::shelf_os::copy_files(&paths, &lang) {
                Ok(()) => json!({ "ok": true }),
                Err(e) => json!({ "ok": false, "error": e }),
            }
        }
        "shelf.clear" => {
            let snap = {
                let core = app.state::<Core>();
                let mut shelf = core.shelf.lock().unwrap();
                shelf.clear();
                shelf.snapshot_event()
            };
            emit_maestro(&app, snap);
            json!({ "ok": true })
        }
        "shelf.open" => {
            let path = app.state::<Core>().shelf.lock().unwrap().get(args["id"].as_str().unwrap_or("")).map(|i| i.path.clone());
            match path.map(|p| agents::desktop::open(std::path::Path::new(&p))) {
                Some(Ok(())) => json!({ "ok": true }),
                Some(Err(e)) => json!({ "ok": false, "error": e.to_string() }),
                None => json!({ "ok": false, "error": tr(&lang, "Файл не найден на полке", "File not found on the shelf") }),
            }
        }
        "shelf.copyPath" => {
            let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let path = app
                .state::<Core>()
                .shelf
                .lock()
                .unwrap()
                .get(id)
                .map(|i| i.path.clone());
            let Some(path) = path else {
                return json!({ "ok": false, "error": tr(&lang, "Файл не найден на полке", "File not found on the shelf") });
            };
            match platform::shelf_os::copy_path(&path, &lang) {
                Ok(()) => json!({ "ok": true }),
                Err(e) => json!({ "ok": false, "error": e }),
            }
        }
        "shelf.dragOut" => {
            let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let path = app
                .state::<Core>()
                .shelf
                .lock()
                .unwrap()
                .get(id)
                .map(|i| i.path.clone());
            let Some(path) = path else {
                return json!({ "ok": false, "error": tr(&lang, "Файл не найден на полке", "File not found on the shelf") });
            };
            let (tx, rx) = std::sync::mpsc::channel();
            let drag_lang = lang.clone();
            #[cfg(target_os = "macos")]
            let island = app.get_webview_window("island").as_ref().and_then(overlay_hwnd).unwrap_or(0);
            let started = app.run_on_main_thread(move || {
                #[cfg(windows)]
                let done = platform::shelf_os::drag_out(&path, &drag_lang);
                #[cfg(target_os = "macos")]
                let done = platform::shelf_os::drag_out(island, &path, &drag_lang);
                let _ = tx.send(done);
            });
            let done = match started {
                Ok(()) => tauri::async_runtime::spawn_blocking(move || rx.recv()).await.ok().and_then(Result::ok),
                Err(_) => None,
            };
            match done.unwrap_or_else(|| Err(tr(&lang, "Не удалось перетащить файл", "Could not drag the file").into())) {
                Ok(()) => json!({ "ok": true }),
                Err(e) => json!({ "ok": false, "error": e }),
            }
        }
        "settings.set" => {
            let Some(key) = args.get("key").and_then(|v| v.as_str()) else {
                return json!({ "ok": false, "error": tr(&lang, "Не указана настройка", "No setting given") });
            };
            let val = args.get("value").cloned().unwrap_or(Value::Null);
            let mut warn_msg: Option<String> = None;
            let (autostart_val, screen_changed, hotkey_changed) = {
                let core = app.state::<Core>();
                let mut s = core.settings.lock().unwrap();
                if let Err(e) = s.set_key_lang(key, val, &lang) {
                    return json!({ "ok": false, "error": e });
                }
                let _ = s.save_to(&core.dir);
                (
                    s.autostart,
                    key == "screen",
                    key.starts_with("hotkey"),
                )
            };
            if key == "autostart" {
                if let Err(e) = platform::autostart::set_autostart(autostart_val, &lang) {
                    warn_msg = Some(e);
                }
                if let Some(item) = app.state::<Core>().autostart_item.lock().unwrap().as_ref() {
                    let _ = item.set_checked(autostart_val);
                }
            }
            if key == "levels" {
                let own = app.state::<Core>().settings.lock().unwrap().levels == "maestro";
                platform::levels::set_maestro(own);
            }
            #[cfg(target_os = "macos")]
            if key == "hideFullscreen" {
                let over = !app.state::<Core>().settings.lock().unwrap().hide_fullscreen;
                if let Some(w) = app.get_webview_window("island").as_ref().and_then(overlay_hwnd) {
                    platform::window::set_over_fullscreen(w, over);
                }
            }
            if screen_changed {
                apply_window_position(&app);
            }
            if hotkey_changed {
                warn_msg = register_hotkeys(&app);
            }
            if matches!(key, "language" | "modesDir" | "boardDir" | "openChat" | "hideInFront") {
                let core = app.state::<Core>();
                let (modes, board, lang, open_chat, hide_in_front) = {
                    let s = core.settings.lock().unwrap();
                    (
                        PathBuf::from(&s.modes_dir),
                        PathBuf::from(&s.board_dir),
                        s.language.clone(),
                        s.open_chat,
                        s.hide_in_front,
                    )
                };
                core.agents.reconfigure(modes, board, &lang, open_chat, hide_in_front);
            }
            emit_settings(&app);
            if key == "language" {
                update_tray_language(&app);
            }
            if let Some(w) = warn_msg {
                json!({ "ok": true, "warning": w })
            } else {
                json!({ "ok": true })
            }
        }
        "modes.examples" => {
            let (lang, dir) = {
                let core = app.state::<Core>();
                let mut s = core.settings.lock().unwrap();
                let dir = tools::examples_dir();
                if let Err(e) = tools::write_examples(&dir, &s.language) {
                    return json!({ "ok": false, "error": e });
                }
                s.modes_dir = dir.to_string_lossy().into_owned();
                let _ = s.save_to(&core.dir);
                (s.language.clone(), dir)
            };
            {
                let core = app.state::<Core>();
                let (board, open_chat, hide_in_front) = {
                    let s = core.settings.lock().unwrap();
                    (PathBuf::from(&s.board_dir), s.open_chat, s.hide_in_front)
                };
                core.agents.reconfigure(dir, board, &lang, open_chat, hide_in_front);
            }
            emit_settings(&app);
            json!({ "ok": true })
        }
        "openSettings" => {
            match open_settings(&app, args.get("section").and_then(Value::as_str)) {
                Ok(()) => json!({ "ok": true }),
                Err(e) => json!({ "ok": false, "error": e }),
            }
        }
        "openStudio" => match open_studio(&app) {
            Ok(()) => json!({ "ok": true }),
            Err(e) => json!({ "ok": false, "error": e }),
        },
        // остров говорит, покажет ли он громкость сам: только тогда показатель Windows прячется
        "levels.ready" => {
            platform::levels::set_ready(args.get("on").and_then(Value::as_bool).unwrap_or(false));
            json!({ "ok": true })
        }
        "awake.set" => {
            tools::awake(args.get("on").and_then(Value::as_bool).unwrap_or(false));
            json!({ "ok": true })
        }
        "system" => tools::load(),
        "note.add" => {
            let file = app.state::<Core>().settings.lock().unwrap().notes_file.clone();
            tools::add_note(&file, args.get("text").and_then(Value::as_str).unwrap_or(""), &lang)
        }
        "update.check" => updates::check(app).await,
        "update.install" => updates::install(&app),
        "quit" => {
            shut_down(&app);
            app.exit(0);
            json!({ "ok": true })
        }
        _ => json!({ "ok": false, "error": format!("{}: {name}", tr(&lang, "Неизвестная команда", "Unknown command")) }),
    }
}

fn shut_down(app: &AppHandle) {
    platform::hotkey::unregister();
    platform::levels::set_maestro(false);
    platform::audio::set_wanted(false);
    tools::awake(false);
    app.state::<Core>().agents.stop();
}

/// Windows перезапустила рисование экрана (сбой видеокарты): прозрачное окно после этого чернеет.
/// Сразу прячем остров, ждём, пока экран успокоится и режим закончит работу, и начинаем заново.
#[cfg(windows)]
fn on_screen_crash(app: &AppHandle) {
    log::log("dwm restarted: hiding the island and restarting");
    set_island_visible(app, false);
    loop {
        std::thread::sleep(std::time::Duration::from_secs(6));
        if !app.state::<Core>().agents.busy() {
            break;
        }
    }
    shut_down(app);
    app.restart();
}

fn setup_tray(app: &AppHandle, autostart: bool) -> tauri::Result<()> {
    let lang = app.state::<Core>().settings.lock().unwrap().language.clone();
    let studio_item = MenuItem::with_id(app, "studio", tr(&lang, "Открыть студию", "Open studio"), true, None::<&str>)?;
    let settings_item = MenuItem::with_id(app, "settings", tr(&lang, "Настройки", "Settings"), true, None::<&str>)?;
    let toggle_item = MenuItem::with_id(app, "toggle", tr(&lang, "Показать / скрыть остров", "Show / hide the island"), true, None::<&str>)?;
    let autostart_item =
        CheckMenuItem::with_id(app, "autostart", tr(&lang, "Автозапуск", "Autostart"), true, autostart, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let restart_item = MenuItem::with_id(app, "restart", tr(&lang, "Перезапустить", "Restart"), true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", tr(&lang, "Выход", "Quit"), true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&studio_item, &toggle_item, &settings_item, &autostart_item, &sep, &restart_item, &quit_item])?;

    *app.state::<Core>().autostart_item.lock().unwrap() = Some(autostart_item.clone());
    *app.state::<Core>().tray_items.lock().unwrap() = Some(TrayItems {
        studio: studio_item.clone(),
        settings: settings_item.clone(),
        toggle: toggle_item.clone(),
        autostart: autostart_item.clone(),
        restart: restart_item.clone(),
        quit: quit_item.clone(),
    });

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("Maestro")
        .on_menu_event(|app, ev| match ev.id().as_ref() {
            "toggle" => toggle_island_by_user(app),
            "settings" => {
                let app = app.clone();
                std::thread::spawn(move || open_settings(&app, None));
            }
            "studio" => {
                let app = app.clone();
                std::thread::spawn(move || open_studio(&app));
            }
            "autostart" => {
                let lang = app.state::<Core>().settings.lock().unwrap().language.clone();
                let next = {
                    let core = app.state::<Core>();
                    let mut s = core.settings.lock().unwrap();
                    s.autostart = !s.autostart;
                    let _ = s.save_to(&core.dir);
                    s.autostart
                };
                if let Err(e) = platform::autostart::set_autostart(next, &lang) {
                    emit_maestro(app, json!({ "type": "error", "text": e }));
                }
                if let Some(item) = app.state::<Core>().autostart_item.lock().unwrap().as_ref() {
                    let _ = item.set_checked(next);
                }
                emit_settings(app);
            }
            "restart" => {
                let app = app.clone();
                std::thread::spawn(move || {
                    shut_down(&app);
                    app.restart();
                });
            }
            "quit" => {
                shut_down(app);
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = ev
            {
                toggle_island_by_user(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    let _ = builder.build(app)?;
    Ok(())
}

/// Программа из Finder видит только системные папки, а `claude` и `node` лежат в других.
#[cfg(target_os = "macos")]
fn widen_path() {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    for d in [home.join(".local/bin"), "/opt/homebrew/bin".into(), "/usr/local/bin".into()] {
        if !dirs.contains(&d) {
            dirs.push(d);
        }
    }
    if let Ok(all) = std::env::join_paths(dirs) {
        std::env::set_var("PATH", all);
    }
}

/// Один вызов на программу: на Mac второй повторно вшивает Info.plist, и сборка падает.
fn context() -> tauri::Context<tauri::Wry> {
    tauri::generate_context!()
}

pub fn run() {
    #[cfg(target_os = "macos")]
    widen_path();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            set_island_visible(app, true);
        }))
        .plugin(tauri_plugin_updater::Builder::new().build())
        // остров закрывают из меню в трее; Alt+F4 и чужая команда «закрыть» не должны гасить программу
        .on_window_event(|w, e| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                if w.label() == "island" {
                    api.prevent_close();
                }
            }
            #[cfg(windows)]
            if matches!(e, tauri::WindowEvent::ScaleFactorChanged { .. }) && w.label() == "island" {
                settle_window_position(w.app_handle());
            }
        })
        .invoke_handler(tauri::generate_handler![cmd])
        .setup(|app| {
            // на Mac программа живёт в строке меню, без значка в Dock
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let handle = app.handle().clone();
            let dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("maestro"));
            log::init(dir.clone());
            updates::Updates::init(&handle);

            let settings = Settings::load_from(&dir);
            let shelf = Shelf::load(dir.clone());

            if was_just_removed(&dir) {
                if let Err(e) = agents::return_to_claude(&dir) {
                    log::log(&format!("reconnect after update: {e}"));
                }
            }

            let sink_app = handle.clone();
            let agents = Hub::start(
                AgentsConfig {
                    modes_dir: PathBuf::from(&settings.modes_dir),
                    board_dir: PathBuf::from(&settings.board_dir),
                    language: settings.language.clone(),
                    open_chat: settings.open_chat,
                    hide_in_front: settings.hide_in_front,
                    data_dir: dir.clone(),
                    claude_dir: None,
                    hook_path: None,
                    claude_bin: None,
                    pipe: None,
                },
                move |ev| emit_maestro(&sink_app, ev),
            );

            let initial_autostart = settings.autostart;
            let own_levels = settings.levels == "maestro";
            app.manage(Core {
                dir,
                settings: Mutex::new(settings),
                shelf: Mutex::new(shelf),
                shape: Mutex::new(IslandShape::default()),
                shown: Mutex::new(true),
                hidden_by_user: Mutex::new(false),
                scale: Mutex::new(1.0),
                agents,
                autostart_item: Mutex::new(None),
                tray_items: Mutex::new(None),
            });

            if let Some(win) = app.get_webview_window("island") {
                if let Some(hwnd) = overlay_hwnd(&win) {
                    platform::window::init_overlay(hwnd);
                    #[cfg(target_os = "macos")]
                    platform::window::set_over_fullscreen(hwnd, !handle.state::<Core>().settings.lock().unwrap().hide_fullscreen);
                    let (look, tell) = (handle.clone(), handle.clone());
                    platform::window::watch_pointer(
                        hwnd,
                        move || {
                            let core = look.state::<Core>();
                            let shown = *core.shown.lock().unwrap();
                            let shape = *core.shape.lock().unwrap();
                            let scale = *core.scale.lock().unwrap();
                            shown.then_some((shape, scale))
                        },
                        move |inside| emit_maestro(&tell, json!({ "type": "pointer", "inside": inside })),
                    );
                }
            }
            apply_window_position(&handle);
            let _ = setup_tray(&handle, initial_autostart);

            // картинки файлов рисуем после старта: большие фото не задерживают окно
            let thumbs = handle.clone();
            std::thread::spawn(move || {
                let core = thumbs.state::<Core>();
                let list = core.shelf.lock().unwrap().without_thumbs();
                if list.is_empty() {
                    return;
                }
                for (id, path, kind) in list {
                    let thumb = shelf::make_thumb(std::path::Path::new(&path), &kind);
                    core.shelf.lock().unwrap().set_thumb(&id, thumb);
                }
                let snap = core.shelf.lock().unwrap().snapshot_event();
                emit_maestro(&thumbs, snap);
            });

            register_hotkeys(&handle);

            // Display/sleep/TaskbarCreated + event-driven fullscreen watcher
            let disp_app = handle.clone();
            let fs_app = handle.clone();
            platform::window::spawn_system_watcher(
                move || {
                    apply_window_position(&disp_app);
                    #[cfg(windows)]
                    settle_window_position(&disp_app);
                },
                move |is_fullscreen| {
                    let core = fs_app.state::<Core>();
                    let hide_fs = core.settings.lock().unwrap().hide_fullscreen;
                    let hidden_user = *core.hidden_by_user.lock().unwrap();
                    if hide_fs && !hidden_user {
                        set_island_visible(&fs_app, !is_fullscreen);
                        if !is_fullscreen {
                            apply_window_position(&fs_app);
                        }
                    }
                },
            );

            #[cfg(windows)]
            {
                let crash_app = handle.clone();
                platform::window::watch_dwm(move || on_screen_crash(&crash_app));
            }

            // Audio spectrum capture (only runs when bands{on:true} && playing && visible)
            let bands_app = handle.clone();
            platform::audio::init(move |ev| {
                emit_maestro(&bands_app, ev);
            });

            // Media sessions & per-app volume
            let media_app = handle.clone();
            platform::media::start(
                move |snap| emit_maestro(&media_app, snap),
                move |playing, pid| platform::audio::set_playback(playing, pid),
            );

            // Event-driven HUD (volume, mute, mic, device, battery)
            let hud_app = handle.clone();
            platform::hud::start(move |ev| {
                emit_maestro(&hud_app, ev);
            });
            platform::levels::set_maestro(own_levels);

            Ok(())
        })
        .run(context())
        .expect("error while running Maestro");
}

/// `maestro.exe --cleanup`: удалитель зовёт это перед удалением файлов. Без окна закрывает запущенный Maestro
/// из этой же папки и убирает его записи из настроек Claude Code; чужие записи остаются как были.
pub fn cleanup() {
    let Some(dir) = config_dir() else { return };
    log::init(dir.clone());
    #[cfg(windows)]
    {
        platform::window::stop_twins();
        platform::levels::release();
    }
    match agents::remove_from_claude(&dir) {
        Ok(true) => {
            let _ = std::fs::write(dir.join(RECONNECT), "");
            log::log("cleanup: disconnected from Claude Code");
        }
        Ok(false) => {}
        Err(e) => log::log(&format!("cleanup: {e}")),
    }
}

/// Метка «только что отключили при удалении». Установщик новой версии сначала удаляет старую:
/// по свежей метке подключение возвращается само.
const RECONNECT: &str = "reconnect";

fn was_just_removed(dir: &std::path::Path) -> bool {
    let mark = dir.join(RECONNECT);
    let age = std::fs::metadata(&mark).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
    let _ = std::fs::remove_file(&mark);
    age.is_some_and(|a| a < std::time::Duration::from_secs(600))
}

/// Та же папка, что даёт Tauri: здесь она нужна до запуска окна.
fn config_dir() -> Option<PathBuf> {
    let context: tauri::Context<tauri::Wry> = context();
    let base = std::env::var_os(if cfg!(windows) { "APPDATA" } else { "HOME" }).map(PathBuf::from)?;
    let base = if cfg!(windows) { base } else { base.join("Library/Application Support") };
    Some(base.join(&context.config().identifier))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connection_returns_only_right_after_an_update() {
        let dir = std::env::temp_dir().join(format!("maestro-mark-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!was_just_removed(&dir));
        std::fs::write(dir.join(RECONNECT), "").unwrap();
        assert!(was_just_removed(&dir));
        assert!(!was_just_removed(&dir), "метка одноразовая");
        std::fs::write(dir.join(RECONNECT), "").unwrap();
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        std::fs::File::options().write(true).open(dir.join(RECONNECT)).unwrap().set_modified(old).unwrap();
        assert!(!was_just_removed(&dir), "удалили давно — сами не подключаемся");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
