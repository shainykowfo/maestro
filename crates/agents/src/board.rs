//! Доска заданий: пары «ГГГГ-ММ-ДД ТЗ — название» и «… DeepSeek — название».

use crate::modes::front_matter;
use crate::text::one_line;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const MAX_ITEMS: usize = 40;
const HEAD: u64 = 16 * 1024;

#[derive(Debug, Clone)]
pub struct Task {
    pub id: String,
    pub title: String,
    pub spec: PathBuf,
    pub report: Option<PathBuf>,
    /// ready, sent, review, accepted.
    pub state: &'static str,
    pub level: String,
    pub at: u64,
}

impl Task {
    pub fn line(&self) -> String {
        format!("Прочитай целиком и выполни {}", self.spec.display())
    }
}

/// Дата и название из имени вида `ГГГГ-ММ-ДД <кто> — название.md`.
fn split_name<'a>(stem: &'a str, who: &str) -> Option<(&'a str, &'a str)> {
    let (date, rest) = stem.split_at_checked(10)?;
    let ok = date.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() });
    let rest = rest.strip_prefix(' ')?.strip_prefix(who)?.strip_prefix(" — ")?;
    (ok && !rest.trim().is_empty()).then_some((date, rest.trim()))
}

fn head(path: &Path) -> String {
    let mut buf = Vec::new();
    if let Ok(f) = fs::File::open(path) {
        let _ = f.take(HEAD).read_to_end(&mut buf);
    }
    String::from_utf8_lossy(&buf).into_owned()
}

/// Значение строки `Статус: …` в отчёте.
pub fn status(report: &str) -> Option<&'static str> {
    let value = report.lines().find_map(|l| {
        let l = l.trim().trim_start_matches(['*', '#', '-', ' ', '>']);
        let l = l.strip_prefix("Статус").or_else(|| l.strip_prefix("статус"))?;
        Some(l.trim_start_matches(['*', ':', ' ']).to_lowercase())
    })?;
    if value.starts_with("принято") {
        Some("accepted")
    } else if value.starts_with("на приёмке") || value.starts_with("на приемке") {
        Some("review")
    } else {
        None
    }
}

fn mtime(path: &Path) -> u64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64)
}

/// `sent` — названия заданий, строки которых уже копировали.
pub fn scan(dir: &Path, sent: &BTreeSet<String>) -> Vec<Task> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut specs: Vec<(String, String, PathBuf)> = Vec::new();
    let mut reports: BTreeMap<String, Vec<(String, PathBuf)>> = BTreeMap::new();
    for e in entries.flatten().take(5000) {
        let path = e.path();
        if path.extension().is_none_or(|x| x != "md") || !path.is_file() {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else { continue };
        if let Some((date, title)) = split_name(stem, "ТЗ") {
            specs.push((date.into(), title.into(), path.clone()));
        } else if let Some((date, title)) = split_name(stem, "DeepSeek") {
            reports.entry(title.into()).or_default().push((date.into(), path.clone()));
        }
    }
    let mut out: Vec<Task> = specs
        .into_iter()
        .map(|(date, title, spec)| {
            let id = format!("{date} {title}");
            // Отчёт того же дня или позже: старый отчёт к новому заданию не относится.
            let report = reports
                .get(&title)
                .and_then(|list| list.iter().filter(|r| r.0 >= date).min_by(|a, b| a.0.cmp(&b.0)))
                .map(|r| r.1.clone());
            let state = match &report {
                Some(r) => status(&head(r)).unwrap_or("sent"),
                None if sent.contains(&id) => "sent",
                None => "ready",
            };
            let at = mtime(&spec).max(report.as_deref().map_or(0, mtime));
            let level = {
                let text = head(&spec);
                let (fields, _) = front_matter(&text);
                ["level", "thinking", "мышление"]
                    .iter()
                    .find_map(|k| fields.get(*k))
                    .map(|v| one_line(v, 16))
                    .unwrap_or_default()
            };
            Task { id, title: one_line(&title, 100), spec, report, state, level, at }
        })
        .collect();
    out.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
    out.truncate(MAX_ITEMS);
    out
}

/// Задания, у которых отчёт только что появился.
pub fn finished(old: &[Task], new: &[Task]) -> Vec<(String, String)> {
    new.iter()
        .filter(|t| matches!(t.state, "review" | "accepted"))
        .filter(|t| old.iter().any(|o| o.id == t.id && matches!(o.state, "ready" | "sent")))
        .map(|t| (t.id.clone(), t.title.clone()))
        .collect()
}

pub fn board_json(tasks: &[Task], done: Option<&(String, String)>) -> Value {
    let list: Vec<Value> = tasks
        .iter()
        .map(|t| {
            let mut o = json!({"id": t.id, "title": t.title, "state": t.state, "line": t.line(), "at": t.at});
            if !t.level.is_empty() {
                o["level"] = json!(t.level);
            }
            if let Some(r) = &t.report {
                o["report"] = json!(r);
            }
            o
        })
        .collect();
    let mut out = json!({"type": "board", "list": list});
    if let Some((id, title)) = done {
        out["done"] = json!({"id": id, "title": title});
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_and_states() {
        let dir = std::env::temp_dir().join(format!("maestro-board-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let w = |name: &str, text: &str| fs::write(dir.join(name), text).unwrap();
        w("2026-12-28 ТЗ — A, 1.md", "---\nlevel: High\n---\nx");
        w("2026-12-28 ТЗ — B.md", "x");
        w("2026-12-28 ТЗ — C.md", "x");
        w("2026-12-27 DeepSeek — C.md", "Статус: принято"); // старее задания
        w("заметка.md", "x");
        let sent = BTreeSet::from(["2026-12-28 B".to_string()]);
        let first = scan(&dir, &sent);
        let state = |l: &[Task], t: &str| l.iter().find(|x| x.title == t).map(|x| x.state);
        assert_eq!(state(&first, "A, 1"), Some("ready"));
        assert_eq!(state(&first, "B"), Some("sent"));
        assert_eq!(state(&first, "C"), Some("ready"));
        assert_eq!(first.iter().find(|x| x.title == "A, 1").map(|x| x.level.as_str()), Some("High"));
        w("2026-12-29 DeepSeek — A, 1.md", "# Отчёт\n**Статус:** на приёмке\n");
        w("2026-12-28 DeepSeek — B.md", "Статус: принято");
        let second = scan(&dir, &sent);
        assert_eq!(state(&second, "A, 1"), Some("review"));
        assert_eq!(state(&second, "B"), Some("accepted"));
        assert_eq!(finished(&first, &second).len(), 2);
        assert!(finished(&second, &second).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
