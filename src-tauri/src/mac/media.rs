//! macOS media control for Spotify and Apple Music via AppleScript (`osascript`).
use serde_json::{json, Value};
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

type MediaSink = Arc<dyn Fn(Value) + Send + Sync>;

static SINK: OnceLock<MediaSink> = OnceLock::new();
static LAST: OnceLock<Mutex<Value>> = OnceLock::new();

fn last() -> &'static Mutex<Value> {
    LAST.get_or_init(|| Mutex::new(json!({ "type": "media", "players": [], "active": Value::Null })))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn osascript(script: &str) -> Option<String> {
    let out = Command::new("/usr/bin/osascript")
        .args(["-e", script])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn start(
    on_snapshot: impl Fn(Value) + Send + Sync + 'static,
    _on_playback_state: impl Fn(bool, Option<u32>) + Send + Sync + 'static,
) {
    let _ = SINK.set(Arc::new(on_snapshot));
    refresh_and_emit();
}

pub fn last_snapshot() -> Value {
    last().lock().unwrap().clone()
}

pub fn refresh_and_emit() {
    let mut players = Vec::new();
    let mut active: Option<String> = None;
    let ts = now_ms();

    for (app, id) in [("Spotify", "Spotify"), ("Music", "Music")] {
        let script = format!(
            r#"if application "{app}" is running then
  tell application "{app}"
    set st to player state as string
    if st is "stopped" then return ""
    set t to name of current track
    set a to artist of current track
    set al to album of current track
    set d to duration of current track
    set p to player position
    return st & "||" & t & "||" & a & "||" & al & "||" & (p as string) & "||" & (d as string)
  end tell
end if"#
        );
        if let Some(line) = osascript(&script).filter(|s| !s.is_empty()) {
            let parts: Vec<&str> = line.split("||").collect();
            if parts.len() >= 6 {
                let playing = parts[0] == "playing";
                let pos = parts[4].parse::<f64>().unwrap_or(0.0);
                let dur = parts[5].parse::<f64>().unwrap_or(0.0);
                let (pos_ms, dur_ms) = if app == "Spotify" {
                    ((pos * 1000.0) as u64, dur as u64)
                } else {
                    ((pos * 1000.0) as u64, (dur * 1000.0) as u64)
                };
                if active.is_none() || playing {
                    active = Some(id.to_string());
                }
                players.push(json!({
                    "id": id,
                    "app": if app == "Music" { "Apple Music" } else { "Spotify" },
                    "title": parts[1],
                    "artist": parts[2],
                    "album": parts[3],
                    "colors": ["#1d3a6b", "#5c255e", "#1c544e"],
                    "playing": playing,
                    "position": pos_ms,
                    "at": ts,
                    "duration": dur_ms,
                    "canSeek": true,
                    "canNext": true,
                    "canPrev": true
                }));
            }
        }
    }

    let snap = json!({ "type": "media", "players": players, "active": active });
    *last().lock().unwrap() = snap.clone();
    if let Some(s) = SINK.get() {
        s(snap);
    }
}

pub fn handle_command(name: &str, args: &Value, lang: &str) -> Value {
    let app = args
        .get("id")
        .and_then(|v| v.as_str())
        .filter(|s| matches!(*s, "Spotify" | "Music"))
        .unwrap_or("Spotify");
    let script = match name {
        "media.toggle" => format!(r#"tell application "{app}" to playpause"#),
        "media.next" => format!(r#"tell application "{app}" to next track"#),
        "media.prev" => format!(r#"tell application "{app}" to previous track"#),
        "media.seek" => {
            let secs = args.get("position").and_then(|v| v.as_u64()).unwrap_or(0) as f64 / 1000.0;
            format!(r#"tell application "{app}" to set player position to {secs}"#)
        }
        "media.volume" => {
            let vol = (args.get("volume").and_then(|v| v.as_f64()).unwrap_or(1.0).clamp(0.0, 1.0) * 100.0) as u32;
            format!(r#"tell application "{app}" to set sound volume to {vol}"#)
        }
        "media.select" => {
            refresh_and_emit();
            return json!({ "ok": true });
        }
        _ => return json!({ "ok": false, "error": format!("{}: {name}", crate::tr(lang, "Неизвестная команда", "Unknown command")) }),
    };
    let _ = osascript(&script);
    refresh_and_emit();
    json!({ "ok": true })
}
