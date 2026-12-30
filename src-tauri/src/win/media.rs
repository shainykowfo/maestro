//! Windows media controller using `GlobalSystemMediaTransportControlsSessionManager` (GSMTC)
//! and per-app audio volume via `ISimpleAudioVolume` (`IAudioSessionManager2`).
use crate::colors::PaletteCache;
use base64::Engine;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    CurrentSessionChangedEventArgs, GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
    MediaPropertiesChangedEventArgs, PlaybackInfoChangedEventArgs, SessionsChangedEventArgs,
    TimelinePropertiesChangedEventArgs,
};
use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Media::Audio::{
    eConsole, eRender, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
    ISimpleAudioVolume, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::core::Interface;

type MediaSink = Arc<dyn Fn(Value) + Send + Sync>;
type StateHook = Arc<dyn Fn(bool, Option<u32>) + Send + Sync>;

struct Inner {
    manager: Option<Manager>,
    active_override: Option<String>,
    palette_cache: PaletteCache,
    last_cover_key: HashMap<String, (String, Option<String>, [String; 3])>,
    last_snapshot: Value,
    sink: Option<MediaSink>,
    state_hook: Option<StateHook>,
}

static STATE: OnceLock<Mutex<Inner>> = OnceLock::new();

fn inner() -> &'static Mutex<Inner> {
    STATE.get_or_init(|| {
        Mutex::new(Inner {
            manager: None,
            active_override: None,
            palette_cache: PaletteCache::new(64),
            last_cover_key: HashMap::new(),
            last_snapshot: json!({ "type": "media", "players": [], "active": Value::Null }),
            sink: None,
            state_hook: None,
        })
    })
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn start(
    on_snapshot: impl Fn(Value) + Send + Sync + 'static,
    on_playback_state: impl Fn(bool, Option<u32>) + Send + Sync + 'static,
) {
    {
        let mut st = inner().lock().unwrap();
        st.sink = Some(Arc::new(on_snapshot));
        st.state_hook = Some(Arc::new(on_playback_state));
    }

    std::thread::spawn(|| {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let Ok(op) = Manager::RequestAsync() else {
            return;
        };
        let Ok(mgr) = op.join() else {
            return;
        };
        {
            let mut st = inner().lock().unwrap();
            st.manager = Some(mgr.clone());
        }

        let (wake, woken) = std::sync::mpsc::channel();
        let _ = WAKE.set(wake);
        // Подписки должны пережить весь поток: он не заканчивается.
        let _ = mgr.SessionsChanged(&TypedEventHandler::<Manager, SessionsChangedEventArgs>::new(|_, _| {
            poke();
            Ok(())
        }));
        let _ = mgr.CurrentSessionChanged(&TypedEventHandler::<Manager, CurrentSessionChangedEventArgs>::new(|_, _| {
            poke();
            Ok(())
        }));
        refresh_and_emit();
        while woken.recv().is_ok() {
            std::thread::sleep(std::time::Duration::from_millis(30));
            while woken.try_recv().is_ok() {}
            refresh_and_emit();
        }
    });
}

/// Подписки живут, пока жив объект сеанса, поэтому сами сеансы храним.
fn subscribe_all_sessions(mgr: &Manager) {
    static SUBBED: OnceLock<Mutex<HashMap<String, Session>>> = OnceLock::new();
    let Ok(sessions) = mgr.GetSessions() else {
        return;
    };
    let mut held = SUBBED.get_or_init(Default::default).lock().unwrap();
    let mut alive = std::collections::HashSet::new();
    for i in 0..sessions.Size().unwrap_or(0) {
        let Ok(s) = sessions.GetAt(i) else { continue };
        let id = s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
        alive.insert(id.clone());
        if held.get(&id).is_some_and(|old| *old == s) {
            continue;
        }
        let _ = s.MediaPropertiesChanged(&TypedEventHandler::<Session, MediaPropertiesChangedEventArgs>::new(|_, _| {
            poke();
            Ok(())
        }));
        let _ = s.PlaybackInfoChanged(&TypedEventHandler::<Session, PlaybackInfoChangedEventArgs>::new(|_, _| {
            poke();
            Ok(())
        }));
        let _ = s.TimelinePropertiesChanged(&TypedEventHandler::<Session, TimelinePropertiesChangedEventArgs>::new(|_, _| {
            poke();
            Ok(())
        }));
        held.insert(id, s);
    }
    held.retain(|id, _| alive.contains(id));
}

static WAKE: OnceLock<std::sync::mpsc::Sender<()>> = OnceLock::new();

/// Просит обновить снимок. Плеер шлёт события пачкой — их разбирает один поток, снимки не обгоняют друг друга.
fn poke() {
    if let Some(w) = WAKE.get() {
        let _ = w.send(());
    }
}

pub fn last_snapshot() -> Value {
    inner().lock().unwrap().last_snapshot.clone()
}

fn refresh_and_emit() {
    let mgr = {
        let st = inner().lock().unwrap();
        st.manager.clone()
    };
    let Some(mgr) = mgr else {
        return;
    };
    subscribe_all_sessions(&mgr);

    let sessions = match mgr.GetSessions() {
        Ok(s) => s,
        Err(_) => return,
    };
    let current_id = mgr
        .GetCurrentSession()
        .ok()
        .and_then(|s| s.SourceAppUserModelId().ok())
        .map(|h| h.to_string());

    let app_volumes = read_app_volumes();
    let count = sessions.Size().unwrap_or(0);
    let mut players = Vec::new();
    // (id, играет, процесс) — из них выбираем, кого показывать
    let mut seen: Vec<(String, bool, Option<u32>)> = Vec::new();
    let ts = now_ms();

    for i in 0..count {
        let Ok(s) = sessions.GetAt(i) else { continue };
        let id = s
            .SourceAppUserModelId()
            .map(|h| h.to_string())
            .unwrap_or_else(|_| format!("player-{i}"));
        let app_name = pretty_app_name(&id);

        let props = s.TryGetMediaPropertiesAsync().ok().and_then(|op| op.join().ok());
        let title = props
            .as_ref()
            .and_then(|p| p.Title().ok())
            .map(|h| h.to_string())
            .unwrap_or_default();
        let artist = props
            .as_ref()
            .and_then(|p| p.Artist().ok())
            .map(|h| h.to_string())
            .unwrap_or_default();
        let album = props
            .as_ref()
            .and_then(|p| p.AlbumTitle().ok())
            .map(|h| h.to_string())
            .unwrap_or_default();

        let track_key = format!("{id}|{title}|{artist}|{album}");
        let (cover, colors) = {
            let cached = inner().lock().unwrap().last_cover_key.get(&id).cloned();
            if let Some((prev_key, prev_cover, prev_colors)) = cached {
                if prev_key == track_key {
                    (prev_cover, prev_colors)
                } else {
                    let bytes = props
                        .as_ref()
                        .and_then(|p| p.Thumbnail().ok())
                        .and_then(read_thumbnail_bytes);
                    let cover = bytes.as_deref().map(bytes_to_data_url);
                    let colors = {
                        let mut st = inner().lock().unwrap();
                        let c = match bytes.as_deref() {
                            Some(b) => st.palette_cache.get_or_compute(&track_key, b),
                            None => crate::colors::extract_from_bytes(&[]),
                        };
                        st.last_cover_key.insert(id.clone(), (track_key, cover.clone(), c.clone()));
                        c
                    };
                    (cover, colors)
                }
            } else {
                let bytes = props
                    .as_ref()
                    .and_then(|p| p.Thumbnail().ok())
                    .and_then(read_thumbnail_bytes);
                let cover = bytes.as_deref().map(bytes_to_data_url);
                let colors = {
                    let mut st = inner().lock().unwrap();
                    let c = match bytes.as_deref() {
                        Some(b) => st.palette_cache.get_or_compute(&track_key, b),
                        None => crate::colors::extract_from_bytes(&[]),
                    };
                    st.last_cover_key.insert(id.clone(), (track_key, cover.clone(), c.clone()));
                    c
                };
                (cover, colors)
            }
        };

        let pb_info = s.GetPlaybackInfo().ok();
        let playing = pb_info
            .as_ref()
            .and_then(|p| p.PlaybackStatus().ok())
            .map(|st| st == PlaybackStatus::Playing)
            .unwrap_or(false);
        let controls = pb_info.as_ref().and_then(|p| p.Controls().ok());
        let can_next = controls
            .as_ref()
            .and_then(|c| c.IsNextEnabled().ok())
            .unwrap_or(false);
        let can_prev = controls
            .as_ref()
            .and_then(|c| c.IsPreviousEnabled().ok())
            .unwrap_or(false);
        let can_seek = controls
            .as_ref()
            .and_then(|c| c.IsPlaybackPositionEnabled().ok())
            .unwrap_or(false);

        let tl = s.GetTimelineProperties().ok();
        let position = tl
            .as_ref()
            .and_then(|t| t.Position().ok())
            .map(|d| (d.Duration / 10_000).max(0) as u64)
            .unwrap_or(0);
        // Позиция верна на момент, когда её сообщил плеер, а не на сейчас (отсчёт Windows — от 1601 года).
        let at = tl
            .as_ref()
            .and_then(|t| t.LastUpdatedTime().ok())
            .map(|d| d.UniversalTime / 10_000 - 11_644_473_600_000)
            .filter(|&t| t > 0 && t as u64 <= ts && ts - (t as u64) < 12 * 3_600_000)
            .map_or(ts, |t| t as u64);
        let duration = tl
            .as_ref()
            .and_then(|t| t.EndTime().ok())
            .map(|d| (d.Duration / 10_000).max(0) as u64)
            .unwrap_or(0);

        let (vol, pid) = match_app_volume(&id, &app_volumes);

        let mut obj = json!({
            "id": id,
            "app": app_name,
            "title": title,
            "artist": artist,
            "album": album,
            "colors": colors,
            "playing": playing,
            "position": position,
            "at": if playing { at } else { ts },
            "duration": duration,
            "canSeek": can_seek,
            "canNext": can_next,
            "canPrev": can_prev,
        });
        // Omit cover honestly when browser/player does not provide one.
        if let Some(c) = cover {
            obj["cover"] = Value::String(c);
        }
        if let Some(v) = vol {
            obj["volume"] = json!(v);
        }

        seen.push((id.clone(), playing, pid));
        players.push(obj);
    }

    // Prune closed players from cover cache so memory stays bounded.
    let alive_ids: std::collections::HashSet<String> = players
        .iter()
        .filter_map(|p| p.get("id").and_then(|v| v.as_str()).map(|s| s.to_string()))
        .collect();

    let active = {
        let mut st = inner().lock().unwrap();
        let was = &st.last_snapshot;
        let last = was["active"].as_str().map(str::to_string);
        let was_playing: Vec<String> = was["players"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| p["playing"] == true)
            .filter_map(|p| p["id"].as_str().map(str::to_string))
            .collect();
        let active = choose(&seen, &was_playing, st.active_override.as_deref(), last.as_deref(), current_id.as_deref());
        if st.active_override.is_some() && st.active_override != active.as_ref().map(|a| a.0.clone()) {
            st.active_override = None;
        }
        active
    };
    let (active_playing, active_pid) = active.as_ref().map_or((false, None), |a| (a.1, a.2));

    let snapshot = json!({
        "type": "media",
        "players": players,
        "active": active.map(|a| a.0),
    });

    let (sink, hook) = {
        let mut st = inner().lock().unwrap();
        st.last_cover_key.retain(|k, _| alive_ids.contains(k));
        st.last_snapshot = snapshot.clone();
        (st.sink.clone(), st.state_hook.clone())
    };
    if let Some(h) = hook {
        h(active_playing, active_pid);
    }
    if let Some(s) = sink {
        s(snapshot);
    }
}

type Seen = (String, bool, Option<u32>);

/// Кого показывать: выбранного рукой, пока не заиграл другой; потом того, кто играет; потом того, кто был.
/// Поставил на паузу — остаётся он же, иначе следующее нажатие включило бы чужой плеер.
fn choose(seen: &[Seen], was_playing: &[String], picked: Option<&str>, last: Option<&str>, system: Option<&str>) -> Option<Seen> {
    let find = |id: Option<&str>| seen.iter().find(|s| Some(s.0.as_str()) == id);
    if let Some(p) = find(picked) {
        if p.1 || !seen.iter().any(|s| s.1 && !was_playing.contains(&s.0)) {
            return Some(p.clone());
        }
    }
    let playing = |id| find(id).filter(|s| s.1);
    playing(last)
        .or_else(|| playing(system))
        .or_else(|| seen.iter().find(|s| s.1))
        .or_else(|| find(last))
        .or_else(|| find(system))
        .or_else(|| seen.first())
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paused_player_stays_on_screen() {
        let s = |id: &str, on| (id.to_string(), on, None);
        let id = |r: Option<Seen>| r.map(|x| x.0).unwrap_or_default();
        let ab = |a, b| vec![s("a", a), s("b", b)];
        let b = vec!["b".to_string()];
        assert_eq!(id(choose(&ab(false, false), &b, None, Some("b"), Some("a"))), "b");
        assert_eq!(id(choose(&ab(true, false), &b, None, Some("b"), Some("b"))), "a");
        assert_eq!(id(choose(&ab(true, true), &b, None, Some("b"), Some("a"))), "b");
        // выбран рукой молчащий: держим, пока не заиграет новый
        assert_eq!(id(choose(&ab(false, true), &b, Some("a"), Some("b"), None)), "a");
        assert_eq!(id(choose(&ab(true, false), &[], Some("b"), Some("b"), None)), "a");
        assert_eq!(id(choose(&[s("a", false)], &b, Some("b"), Some("b"), None)), "a");
        assert!(choose(&[], &b, None, Some("b"), None).is_none());
    }
}

pub fn handle_command(name: &str, args: &Value, lang: &str) -> Value {
    let id = args.get("id").and_then(|v| v.as_str()).map(|s| s.to_string());
    if name == "media.select" {
        if let Some(id) = id {
            inner().lock().unwrap().active_override = Some(id);
            poke();
            return json!({ "ok": true });
        }
        return json!({ "ok": false, "error": crate::tr(lang, "Не указан плеер", "No player given") });
    }
    if name == "media.volume" {
        let Some(vol) = args.get("volume").and_then(|v| v.as_f64()) else {
            return json!({ "ok": false, "error": crate::tr(lang, "Не указана громкость", "No volume given") });
        };
        let target_id = id.or_else(|| {
            inner().lock().unwrap().last_snapshot
                .get("active")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
        });
        let Some(tid) = target_id else {
            return json!({ "ok": false, "error": crate::tr(lang, "Нет активного плеера", "No active player") });
        };
        return match set_app_volume(&tid, vol.clamp(0.0, 1.0) as f32, lang) {
            Ok(()) => {
                poke();
                json!({ "ok": true })
            }
            Err(e) => json!({ "ok": false, "error": e }),
        };
    }

    let Some(session) = find_session(id.as_deref()) else {
        return json!({ "ok": false, "error": crate::tr(lang, "Плеер не найден", "Player not found") });
    };

    let res = match name {
        "media.toggle" => session.TryTogglePlayPauseAsync().and_then(|op| op.join()),
        "media.next" => session.TrySkipNextAsync().and_then(|op| op.join()),
        "media.prev" => session.TrySkipPreviousAsync().and_then(|op| op.join()),
        "media.seek" => {
            let Some(pos_ms) = args.get("position").and_then(|v| v.as_u64()) else {
                return json!({ "ok": false, "error": crate::tr(lang, "Не указана позиция перемотки", "No seek position given") });
            };
            let ticks = (pos_ms as i64).saturating_mul(10_000);
            session.TryChangePlaybackPositionAsync(ticks).and_then(|op| op.join())
        }
        _ => return json!({ "ok": false, "error": format!("{}: {name}", crate::tr(lang, "Неизвестная команда", "Unknown command")) }),
    };

    match res {
        Ok(_) => {
            poke();
            json!({ "ok": true })
        }
        Err(e) => json!({ "ok": false, "error": e.to_string() }),
    }
}

fn find_session(id: Option<&str>) -> Option<Session> {
    let mgr = inner().lock().unwrap().manager.clone()?;
    if let Some(target) = id {
        let sessions = mgr.GetSessions().ok()?;
        let count = sessions.Size().unwrap_or(0);
        for i in 0..count {
            let s = sessions.GetAt(i).ok()?;
            let sid = s.SourceAppUserModelId().ok()?.to_string();
            if sid.eq_ignore_ascii_case(target) {
                return Some(s);
            }
        }
    }
    mgr.GetCurrentSession().ok()
}

fn pretty_app_name(aumid: &str) -> String {
    let low = aumid.to_ascii_lowercase();
    if low.contains("spotify") {
        "Spotify".into()
    } else if low.contains("msedge") || low.contains("edge") {
        "Edge".into()
    } else if low.contains("chrome") {
        "Chrome".into()
    } else if low.contains("firefox") {
        "Firefox".into()
    } else if low.contains("brave") {
        "Brave".into()
    } else if low.contains("telegram") {
        "Telegram".into()
    } else if low.contains("vlc") {
        "VLC".into()
    } else {
        aumid
            .rsplit('\\')
            .next()
            .unwrap_or(aumid)
            .split('!')
            .next()
            .unwrap_or(aumid)
            .trim_end_matches(".exe")
            .to_string()
    }
}

fn read_thumbnail_bytes(thumb: IRandomAccessStreamReference) -> Option<Vec<u8>> {
    let stream = thumb.OpenReadAsync().ok()?.join().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > 4 * 1024 * 1024 {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).ok()?).ok()?;
    let loaded = reader.LoadAsync(size as u32).ok()?.join().ok()?;
    let mut buf = vec![0u8; loaded as usize];
    reader.ReadBytes(&mut buf).ok()?;
    Some(buf)
}

fn bytes_to_data_url(bytes: &[u8]) -> String {
    let mime = if bytes.starts_with(b"\x89PNG") {
        "image/png"
    } else if bytes.starts_with(b"RIFF") && bytes.len() > 12 && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else {
        "image/jpeg"
    };
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    format!("data:{mime};base64,{b64}")
}

struct AppAudioSession {
    pid: u32,
    exe_lower: String,
    volume: f32,
}

fn process_exe_name(pid: u32) -> String {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let out = if QueryFullProcessImageNameW(
            h,
            PROCESS_NAME_FORMAT(0),
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok()
        {
            let full = String::from_utf16_lossy(&buf[..len as usize]);
            full.rsplit('\\').next().unwrap_or("").to_ascii_lowercase()
        } else {
            String::new()
        };
        let _ = CloseHandle(h);
        out
    }
}

fn read_app_volumes() -> Vec<AppAudioSession> {
    let mut out = Vec::new();
    unsafe {
        let Ok(enumerator): windows::core::Result<IMMDeviceEnumerator> =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
        else {
            return out;
        };
        let Ok(dev) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) else {
            return out;
        };
        let Ok(mgr) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
            return out;
        };
        let Ok(list) = mgr.GetSessionEnumerator() else {
            return out;
        };
        let count = list.GetCount().unwrap_or(0);
        for i in 0..count {
            let Ok(ctrl) = list.GetSession(i) else { continue };
            let Ok(c2): windows::core::Result<IAudioSessionControl2> = ctrl.cast() else {
                continue;
            };
            let pid = c2.GetProcessId().unwrap_or(0);
            if pid == 0 {
                continue;
            }
            let Ok(vol): windows::core::Result<ISimpleAudioVolume> = ctrl.cast() else {
                continue;
            };
            let v = vol.GetMasterVolume().unwrap_or(1.0).clamp(0.0, 1.0);
            out.push(AppAudioSession {
                pid,
                exe_lower: process_exe_name(pid),
                volume: v,
            });
        }
    }
    out
}

fn match_app_volume(aumid: &str, sessions: &[AppAudioSession]) -> (Option<f32>, Option<u32>) {
    let low = aumid.to_ascii_lowercase();
    let stem = low
        .rsplit('\\')
        .next()
        .unwrap_or(&low)
        .split('!')
        .next()
        .unwrap_or(&low)
        .trim_end_matches(".exe");
    for s in sessions {
        let exe_stem = s.exe_lower.trim_end_matches(".exe");
        if !exe_stem.is_empty() && (low.contains(exe_stem) || stem.contains(exe_stem)) {
            return (Some(s.volume), Some(s.pid));
        }
    }
    (None, None)
}

fn set_app_volume(aumid: &str, level: f32, lang: &str) -> Result<(), String> {
    let low = aumid.to_ascii_lowercase();
    let stem = low
        .rsplit('\\')
        .next()
        .unwrap_or(&low)
        .split('!')
        .next()
        .unwrap_or(&low)
        .trim_end_matches(".exe");
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let dev = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|e| e.to_string())?;
        let mgr = dev
            .Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)
            .map_err(|e| e.to_string())?;
        let list = mgr.GetSessionEnumerator().map_err(|e| e.to_string())?;
        let count = list.GetCount().unwrap_or(0);
        let mut matched = false;
        for i in 0..count {
            let Ok(ctrl) = list.GetSession(i) else { continue };
            let Ok(c2): windows::core::Result<IAudioSessionControl2> = ctrl.cast() else {
                continue;
            };
            let pid = c2.GetProcessId().unwrap_or(0);
            if pid == 0 {
                continue;
            }
            let exe = process_exe_name(pid);
            let exe_stem = exe.trim_end_matches(".exe");
            if !exe_stem.is_empty() && (low.contains(exe_stem) || stem.contains(exe_stem)) {
                if let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() {
                    vol.SetMasterVolume(level, std::ptr::null())
                        .map_err(|e| e.to_string())?;
                    matched = true;
                }
            }
        }
        if matched {
            Ok(())
        } else {
            Err(crate::tr(lang, "Аудиопоток этой программы не найден", "Audio stream of this program was not found").into())
        }
    }
}
