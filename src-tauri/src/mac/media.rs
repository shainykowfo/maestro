//! macOS player control: Spotify and Apple Music answer through AppleScript (`osascript`).
//! A player that is not running is never asked, so nothing is launched by accident.
use crate::colors::{extract_from_bytes, Palette};
use base64::Engine;
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::NSString;
use serde_json::{json, Value};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

type MediaSink = Arc<dyn Fn(Value) + Send + Sync>;

static SINK: OnceLock<MediaSink> = OnceLock::new();
static LAST: Mutex<Option<Value>> = Mutex::new(None);
static CHOSEN: Mutex<Option<String>> = Mutex::new(None);
/// Cover of the current track of each player: (player, track, data url, colors).
static COVERS: Mutex<Vec<(&'static str, String, Option<String>, Palette)>> = Mutex::new(Vec::new());
/// One question at a time, otherwise answers overtake each other.
static ASKING: Mutex<()> = Mutex::new(());

/// Name for AppleScript, name for people, bundle.
const PLAYERS: [(&str, &str, &str); 2] = [("Spotify", "Spotify", "com.spotify.client"), ("Music", "Apple Music", "com.apple.Music")];
/// Cannot occur in a title.
const SEP: char = '\u{1f}';

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn running(bundle: &str) -> bool {
    autoreleasepool(|_| unsafe {
        let id = NSString::from_str(bundle);
        let apps: Retained<AnyObject> = msg_send![class!(NSRunningApplication), runningApplicationsWithBundleIdentifier: &*id];
        let n: usize = msg_send![&*apps, count];
        n > 0
    })
}

fn osascript(script: &str) -> Option<String> {
    let out = Command::new("/usr/bin/osascript").args(["-e", script]).stdin(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim_end_matches('\n').to_string())
}

/// Times go out as whole milliseconds: fractions are written with a comma on a German or Russian Mac.
fn state_script(app: &str) -> String {
    let duration = if app == "Spotify" { "duration of current track" } else { "(duration of current track) * 1000" };
    format!(
        r#"tell application "{app}"
if player state is stopped then return ""
set s to character id 31
set p to "0"
if player state is playing then set p to "1"
set t to current track
return p & s & (name of t) & s & (artist of t) & s & (album of t) & s & ((round (player position * 1000)) as string) & s & ((round ({duration})) as string) & s & (sound volume as string)
end tell"#
    )
}

#[derive(Debug, PartialEq)]
struct Track {
    playing: bool,
    title: String,
    artist: String,
    album: String,
    position: u64,
    duration: u64,
    volume: f64,
}

/// Large numbers may come as `1.23E+6` or `1,23E+6`.
fn number(s: &str) -> f64 {
    s.trim().replace(',', ".").parse().unwrap_or(0.0)
}

fn parse(line: &str) -> Option<Track> {
    let p: Vec<&str> = line.split(SEP).collect();
    (p.len() == 7).then(|| Track {
        playing: p[0] == "1",
        title: p[1].into(),
        artist: p[2].into(),
        album: p[3].into(),
        position: number(p[4]) as u64,
        duration: number(p[5]) as u64,
        volume: (number(p[6]) / 100.0).clamp(0.0, 1.0),
    })
}

fn data_url(bytes: &[u8]) -> String {
    let mime = if bytes.starts_with(b"\x89PNG") { "image/png" } else { "image/jpeg" };
    format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// Music hands over the picture itself, Spotify gives an address on its own server.
fn cover_bytes(app: &str) -> Option<Vec<u8>> {
    if app == "Spotify" {
        let url = osascript(r#"tell application "Spotify" to return artwork url of current track"#)?;
        let host = url.strip_prefix("https://")?.split('/').next()?;
        if !(host.ends_with(".scdn.co") || host.ends_with(".spotifycdn.com")) {
            return None;
        }
        let out = Command::new("/usr/bin/curl").args(["-sf", "--max-time", "6", "--max-filesize", "4000000", "--", &url]).output().ok()?;
        return Some(out.stdout).filter(|b| out.status.success() && !b.is_empty());
    }
    let file = std::env::temp_dir().join(format!("maestro-cover-{}", std::process::id()));
    let script = format!(
        r#"tell application "Music" to set d to raw data of artwork 1 of current track
set f to open for access POSIX file "{}" with write permission
set eof f to 0
write d to f
close access f"#,
        file.display()
    );
    let done = osascript(&script);
    let bytes = std::fs::read(&file).ok();
    let _ = std::fs::remove_file(&file);
    done.and(bytes).filter(|b| !b.is_empty())
}

fn cover(app: &'static str, track: &str) -> (Option<String>, Palette) {
    if let Some(c) = COVERS.lock().unwrap().iter().find(|c| c.0 == app && c.1 == track) {
        return (c.2.clone(), c.3.clone());
    }
    let bytes = cover_bytes(app);
    let found = (bytes.as_deref().map(data_url), extract_from_bytes(bytes.as_deref().unwrap_or(&[])));
    let mut all = COVERS.lock().unwrap();
    all.retain(|c| c.0 != app);
    all.push((app, track.to_string(), found.0.clone(), found.1.clone()));
    found
}

fn empty() -> Value {
    json!({ "type": "media", "players": [], "active": Value::Null })
}

pub fn start(
    on_snapshot: impl Fn(Value) + Send + Sync + 'static,
    _on_playback_state: impl Fn(bool, Option<u32>) + Send + Sync + 'static,
) {
    let _ = SINK.set(Arc::new(on_snapshot));
    // macOS tells nobody about a track change: look every two seconds while a player is open
    std::thread::spawn(|| loop {
        refresh_and_emit();
        std::thread::sleep(Duration::from_secs(2));
    });
}

pub fn last_snapshot() -> Value {
    LAST.lock().unwrap().clone().unwrap_or_else(empty)
}

pub fn refresh_and_emit() {
    let _one = ASKING.lock().unwrap();
    let (mut players, mut active) = (Vec::new(), None::<(bool, String)>);
    let chosen = CHOSEN.lock().unwrap().clone();
    for (app, label, bundle) in PLAYERS {
        if !running(bundle) {
            continue;
        }
        let Some(t) = osascript(&state_script(app)).as_deref().and_then(parse) else { continue };
        let (cover, colors) = cover(app, &format!("{}|{}|{}", t.title, t.artist, t.album));
        let better = match &active {
            None => true,
            Some((playing, _)) => chosen.as_deref() == Some(app) || t.playing && !playing && chosen.is_none(),
        };
        if better {
            active = Some((t.playing, app.to_string()));
        }
        let mut p = json!({
            "id": app, "app": label, "title": t.title, "artist": t.artist, "album": t.album, "colors": colors,
            "playing": t.playing, "position": t.position, "at": now_ms(), "duration": t.duration, "volume": t.volume,
            "canSeek": true, "canNext": true, "canPrev": true
        });
        if let Some(c) = cover {
            p["cover"] = json!(c);
        }
        players.push(p);
    }
    let snap = json!({ "type": "media", "players": players, "active": active.map(|a| a.1) });
    let quiet = {
        let mut last = LAST.lock().unwrap();
        let none = |v: &Value| v["players"].as_array().is_none_or(|p| p.is_empty());
        let quiet = none(&snap) && last.as_ref().is_some_and(none);
        *last = Some(snap.clone());
        quiet
    };
    if let (false, Some(s)) = (quiet, SINK.get()) {
        s(snap);
    }
}

pub fn handle_command(name: &str, args: &Value, lang: &str) -> Value {
    let id = args["id"].as_str().map(str::to_string).or_else(|| last_snapshot()["active"].as_str().map(str::to_string));
    let Some((app, _, bundle)) = PLAYERS.into_iter().find(|p| Some(p.0) == id.as_deref()) else {
        return json!({ "ok": false, "error": crate::tr(lang, "Плеер не найден", "No player found") });
    };
    let what = match name {
        "media.toggle" => "playpause".to_string(),
        "media.next" => "next track".to_string(),
        "media.prev" => "previous track".to_string(),
        "media.seek" => format!("set player position to {}", args["position"].as_f64().unwrap_or(0.0).max(0.0) / 1000.0),
        "media.volume" => format!("set sound volume to {}", (args["volume"].as_f64().unwrap_or(1.0).clamp(0.0, 1.0) * 100.0).round() as u32),
        "media.select" => {
            *CHOSEN.lock().unwrap() = Some(app.to_string());
            refresh_and_emit();
            return json!({ "ok": true });
        }
        _ => return json!({ "ok": false, "error": format!("{}: {name}", crate::tr(lang, "Неизвестная команда", "Unknown command")) }),
    };
    if !running(bundle) || osascript(&format!(r#"tell application "{app}" to {what}"#)).is_none() {
        let text = crate::tr(
            lang,
            "Плеер не ответил. Разрешите Maestro управлять им: Системные настройки → Конфиденциальность → Автоматизация",
            "The player did not answer. Let Maestro control it: System Settings → Privacy & Security → Automation",
        );
        return json!({ "ok": false, "error": text });
    }
    refresh_and_emit();
    json!({ "ok": true })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_answer_of_a_player() {
        let t = parse("1\u{1f}A || B\u{1f}C\u{1f}\u{1f}12345\u{1f}1,8E+5\u{1f}50").unwrap();
        assert_eq!((t.playing, t.title.as_str(), t.position, t.duration, t.volume), (true, "A || B", 12345, 180_000, 0.5));
        assert!(parse("").is_none());
    }

    /// A misspelled script would only show up as an empty island.
    #[test]
    fn scripts_compile_for_music() {
        let out = std::env::temp_dir().join("maestro-test.scpt");
        let run = Command::new("/usr/bin/osacompile").arg("-o").arg(&out).args(["-e", &state_script("Music")]).output().unwrap();
        assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
        let _ = std::fs::remove_file(out);
    }
}
