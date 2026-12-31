//! Track covers. A browser first reports its own icon and sends the real picture a moment later,
//! so the picture is read again after a track change, and the icon itself is never shown as a cover.
use crate::colors::{content_hash, extract_from_bytes, Palette, PaletteCache};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// Когда заглянуть ещё раз после смены трека.
const AGAIN: [u64; 3] = [400, 1200, 3000];

#[derive(Default)]
struct Art {
    track: String,
    artist: String,
    hash: u64,
    /// Картинка осталась от прошлого трека: плеер ещё не прислал новую.
    inherited: bool,
    before: (u64, String),
    due: Vec<Instant>,
    cover: Option<String>,
    colors: Option<Palette>,
}

pub struct Covers {
    arts: HashMap<String, Art>,
    /// Значки программ по плеерам: это не обложки.
    icons: HashMap<String, HashSet<u64>>,
    palettes: PaletteCache,
}

impl Default for Covers {
    fn default() -> Self {
        Covers { arts: HashMap::new(), icons: HashMap::new(), palettes: PaletteCache::new(64) }
    }
}

fn is_browser(id: &str) -> bool {
    let id = id.to_lowercase();
    ["chrome", "msedge", "brave", "firefox", "opera", "vivaldi", "yandex", "chromium"].iter().any(|b| id.contains(b))
        // Firefox называет себя набором цифр
        || (id.len() >= 15 && id.chars().all(|c| c.is_ascii_hexdigit()))
}

impl Covers {
    /// Надо ли читать картинку сейчас. `fresh` — плеер сообщил об изменении.
    pub fn wants(&mut self, id: &str, track: &str, fresh: bool, now: Instant) -> bool {
        let art = self.arts.entry(id.to_string()).or_default();
        if art.track != track || art.due.is_empty() && art.colors.is_none() {
            art.before = (art.hash, std::mem::take(&mut art.artist));
            art.track = track.to_string();
            art.hash = 0;
            art.due = AGAIN.iter().map(|ms| now + Duration::from_millis(*ms)).collect();
            return true;
        }
        let waiting = art.due.len();
        art.due.retain(|t| *t > now);
        fresh || art.due.len() < waiting
    }

    pub fn put(&mut self, id: &str, artist: &str, bytes: Option<&[u8]>) {
        let hash = bytes.map_or(0, content_hash);
        let art = self.arts.entry(id.to_string()).or_default();
        art.artist = artist.to_string();
        if art.hash == hash && art.colors.is_some() && !art.due.is_empty() {
            return;
        }
        if is_browser(id) {
            let icons = self.icons.entry(id.to_string()).or_default();
            // Первую картинку трека почти сразу сменила другая — первой был значок программы.
            if art.hash != 0 && hash != 0 && art.hash != hash && !art.inherited && !art.due.is_empty() {
                icons.insert(art.hash);
            }
            // Прошло три секунды, а картинка та же, что у трека другого автора, — тоже значок.
            let (was, who) = &art.before;
            if hash != 0 && *was == hash && art.due.is_empty() && !who.is_empty() && !artist.is_empty() && who != artist {
                icons.insert(hash);
            }
        }
        art.inherited = hash != 0 && hash == art.before.0;
        art.hash = hash;
        let real = bytes.filter(|_| !self.icons.get(id).is_some_and(|i| i.contains(&hash)));
        art.cover = real.map(super::media::bytes_to_data_url);
        art.colors = Some(real.map_or_else(|| extract_from_bytes(&[]), |b| self.palettes.get_or_compute(b)));
    }

    pub fn look(&self, id: &str) -> (Option<String>, Palette) {
        let art = self.arts.get(id);
        (
            art.and_then(|a| a.cover.clone()),
            art.and_then(|a| a.colors.clone()).unwrap_or_else(|| extract_from_bytes(&[])),
        )
    }

    /// Через сколько снова заглянуть в плеер; `None` — ждать его событий.
    pub fn next_look(&self, now: Instant) -> Option<Duration> {
        self.arts.values().flat_map(|a| &a.due).min().map(|t| t.saturating_duration_since(now))
    }

    pub fn keep(&mut self, alive: impl Fn(&str) -> bool) {
        self.arts.retain(|id, _| alive(id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LION: &[u8] = b"lion";

    fn at(c: &mut Covers, id: &str, track: &str, artist: &str, ms: u64, start: Instant, art: &[u8]) -> bool {
        let read = c.wants(id, track, false, start + Duration::from_millis(ms));
        if read {
            c.put(id, artist, Some(art));
        }
        read
    }

    #[test]
    fn browser_icon_gives_way_to_the_real_cover() {
        let (mut c, t) = (Covers::default(), Instant::now());
        assert!(at(&mut c, "Brave", "a", "A", 0, t, LION));
        assert!(!at(&mut c, "Brave", "a", "A", 100, t, LION), "до срока картинку не перечитываем");
        assert!(at(&mut c, "Brave", "a", "A", 450, t, b"cover-a"));
        assert!(c.look("Brave").0.is_some());
        // У следующего трека значок уже узнан и не показывается.
        assert!(at(&mut c, "Brave", "b", "B", 9000, t, LION));
        assert!(c.look("Brave").0.is_none());
        assert!(at(&mut c, "Brave", "b", "B", 9450, t, b"cover-b"));
        assert!(c.look("Brave").0.is_some());
    }

    #[test]
    fn late_cover_of_the_previous_track_is_not_an_icon() {
        let (mut c, t) = (Covers::default(), Instant::now());
        for ms in [0, 450, 1300, 3100] {
            at(&mut c, "Brave", "a", "A", ms, t, b"cover-a");
        }
        at(&mut c, "Brave", "b", "B", 9000, t, b"cover-a");
        at(&mut c, "Brave", "b", "B", 9450, t, b"cover-b");
        at(&mut c, "Brave", "a", "A", 20000, t, b"cover-a");
        assert!(c.look("Brave").0.is_some());
    }

    #[test]
    fn same_picture_for_different_artists_is_the_browser_icon() {
        let (mut c, t) = (Covers::default(), Instant::now());
        for (track, artist, from) in [("a", "A", 0), ("b", "B", 9000)] {
            for ms in [0, 450, 1300, 3100] {
                at(&mut c, "Brave", track, artist, from + ms, t, LION);
            }
        }
        assert!(c.look("Brave").0.is_none());
        // В плеере один альбом — одна обложка: там правило не действует.
        for (track, artist, from) in [("a", "A", 0), ("b", "B", 9000)] {
            for ms in [0, 450, 1300, 3100] {
                at(&mut c, "Spotify.exe", track, artist, from + ms, t, LION);
            }
        }
        assert!(c.look("Spotify.exe").0.is_some());
    }

    #[test]
    fn after_the_last_look_the_player_is_left_alone() {
        let (mut c, t) = (Covers::default(), Instant::now());
        for ms in [0, 450, 1300, 3100] {
            at(&mut c, "x", "a", "A", ms, t, b"1");
        }
        assert!(c.next_look(t).is_none());
        assert!(!c.wants("x", "a", false, t + Duration::from_secs(60)));
        assert!(c.wants("x", "a", true, t + Duration::from_secs(60)));
    }
}
