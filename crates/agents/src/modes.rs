//! Режимы: файлы `*.md`, запуск `claude -p`, отчёт и карточки.

use crate::desktop;
use crate::text::{action, cut, one_line, Lang};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

const MAX_FILE: u64 = 64 * 1024;
const MAX_LINE: u64 = 4 * 1024 * 1024;
const MAX_REPORT: usize = 200_000;
const MAX_REJECTED: usize = 200;
const MAX_HISTORY: usize = 12;
const MAX_STEPS: usize = 40;
const MAX_CHANGES: usize = 100;
/// Папка отчётов внутри папки режимов.
pub const REPORTS: &str = "Отчёты";
/// Папка отчётов для новой английской установки.
pub const REPORTS_EN: &str = "Reports";

#[derive(Debug, Clone)]
pub struct Mode {
    pub id: String,
    pub name: String,
    pub icon: String,
    /// Одна фраза о том, что режим сделает: строка `about` в шапке файла.
    pub about: String,
    pub color: String,
    pub folder: PathBuf,
    pub edit: bool,
    pub model: String,
    pub minutes: u64,
    /// Команды, которые режиму с правками можно запускать самому: `node "find.js" *`.
    pub commands: Vec<String>,
    pub task: String,
}

/// Шапка `--- key: value ---` и текст под ней.
pub fn front_matter(text: &str) -> (BTreeMap<String, String>, &str) {
    let mut map = BTreeMap::new();
    let text = text.trim_start_matches('\u{feff}');
    let Some(rest) = text.strip_prefix("---") else { return (map, text) };
    let Some(end) = rest.find("\n---") else { return (map, text) };
    for line in rest[..end].lines() {
        if let Some((k, v)) = line.split_once(':') {
            let v = v.trim().trim_matches(['"', '\'']);
            map.insert(k.trim().to_lowercase(), v.to_string());
        }
    }
    let body = &rest[end + 4..];
    (map, body.find('\n').map_or("", |i| &body[i + 1..]))
}

pub fn parse_mode(id: &str, text: &str) -> Option<Mode> {
    let (head, body) = front_matter(text);
    if head.is_empty() || body.trim().is_empty() {
        return None;
    }
    let get = |k: &str| head.get(k).map(String::as_str).unwrap_or("");
    let color = get("color");
    let color_ok = color.len() == 7
        && color.starts_with('#')
        && color[1..].chars().all(|c| c.is_ascii_hexdigit());
    let model = get("model");
    let model_ok = model.len() < 64
        && !model.starts_with('-')
        && model.chars().all(|c| c.is_ascii_alphanumeric() || "-.[]_".contains(c));
    Some(Mode {
        id: id.to_string(),
        name: one_line(if get("name").is_empty() { id } else { get("name") }, 60),
        icon: one_line(if get("icon").is_empty() { "spark" } else { get("icon") }, 24),
        color: if color_ok { color.to_string() } else { "#7c9cff".to_string() },
        folder: PathBuf::from(get("folder")),
        // Всё, что не `edit`, — только чтение.
        edit: get("access").eq_ignore_ascii_case("edit"),
        model: if model_ok { model.to_string() } else { String::new() },
        about: one_line(get("about"), 160),
        minutes: get("minutes").parse::<u64>().unwrap_or(15).clamp(1, 240),
        commands: get("commands")
            .split(';')
            .map(str::trim)
            // Разрешаем только точное начало команды: `*` или `node *` открыли бы всё.
            .filter(|c| c.split_whitespace().count() > 1 && c.len() < 200 && !c.contains(['(', ')', '\n']))
            .filter(|c| c.split_whitespace().nth(1).is_some_and(|w| w.chars().any(char::is_alphanumeric)))
            .take(8)
            .map(String::from)
            .collect(),
        task: cut(body.trim(), 20_000),
    })
}

pub fn load(dir: &Path) -> Vec<Mode> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<Mode> = entries
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            if path.extension().is_none_or(|x| !x.eq_ignore_ascii_case("md")) {
                return None;
            }
            let meta = fs::metadata(&path).ok()?;
            if !meta.is_file() || meta.len() > MAX_FILE {
                return None;
            }
            let id = path.file_stem()?.to_str()?.to_string();
            parse_mode(&id, &fs::read_to_string(&path).ok()?)
        })
        .take(50)
        .collect();
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Card {
    pub id: String,
    pub title: String,
    pub why: String,
    pub plan: String,
    pub state: String,
}

/// Итог, который режим подвёл сам.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Verdict {
    pub title: String,
    pub done: Vec<String>,
    pub check: String,
    pub left: String,
}

/// Файл, который режим изменил на самом деле: берём из ответов инструментов, а не из слов модели.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Change {
    pub path: PathBuf,
    pub name: String,
    pub created: bool,
    pub added: usize,
    pub removed: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Step {
    pub text: String,
    pub at: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Run {
    pub id: String,
    /// id режима (имя файла без расширения).
    pub mode: String,
    pub name: String,
    /// Какое предложение выполняется, если это продолжение.
    pub task: String,
    /// Само предложение: не вышло — вернётся в список.
    pub doing: Option<Card>,
    /// Чат Claude Code, в котором шла работа.
    pub session: String,
    pub finished_at: u64,
    pub steps: Vec<Step>,
    pub verdict: Option<Verdict>,
    pub changes: Vec<Change>,
    /// Правки уже возвращены назад.
    pub undone: bool,
    /// Итог человек уже видел.
    pub seen: bool,
    /// Чат уже открывали.
    pub opened: bool,
    /// running, done, failed, stopped.
    pub state: String,
    pub started_at: u64,
    pub step: String,
    pub report: String,
    pub error: String,
    pub cards: Vec<Card>,
    pub folder: PathBuf,
}

impl Run {
    pub fn step(&mut self, text: String, at: u64) {
        self.steps.push(Step { text: text.clone(), at });
        let extra = self.steps.len().saturating_sub(MAX_STEPS);
        self.steps.drain(..extra);
        self.step = text;
    }

    /// Правки одного файла складываем в одну строку. `true` — файл встретился впервые.
    pub fn change(&mut self, c: Change) -> bool {
        if let Some(old) = self.changes.iter_mut().find(|x| x.path == c.path) {
            old.added += c.added;
            old.removed += c.removed;
            return false;
        }
        let room = self.changes.len() < MAX_CHANGES;
        if room {
            self.changes.push(c);
        }
        room
    }
}

/// Прежний вид файла, чтобы вернуть его назад.
#[derive(Debug, Serialize, Deserialize)]
pub struct Copy {
    pub path: PathBuf,
    /// `None` — файла не было, его создал режим.
    pub before: Option<String>,
    /// Отпечаток того, что режим оставил; изменилось после — не трогаем.
    #[serde(default)]
    pub after: Option<(u64, u64)>,
}

/// Длина и FNV-1a содержимого.
pub fn print(path: &Path) -> Option<(u64, u64)> {
    let bytes = fs::read(path).ok()?;
    let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3));
    Some((bytes.len() as u64, hash))
}

/// Возвращает файлы, какими они были до режима. Отдаёт, сколько вернул и что оставил.
pub fn undo(copies: &[Copy]) -> (usize, Vec<PathBuf>) {
    let (mut back, mut left) = (0, Vec::new());
    for c in copies {
        let done = c.after.is_some()
            && print(&c.path) == c.after
            && match &c.before {
                // Claude отдаёт текст с \n и без метки: возвращаем так, как было в файле.
                Some(text) => {
                    let now = fs::read(&c.path).unwrap_or_default();
                    let mut old = text.replace("\r\n", "\n");
                    if now.windows(2).any(|w| w == b"\r\n") {
                        old = old.replace('\n', "\r\n");
                    }
                    if now.starts_with("\u{feff}".as_bytes()) && !old.starts_with('\u{feff}') {
                        old.insert(0, '\u{feff}');
                    }
                    crate::claude::write_atomic(&c.path, old.as_bytes()).is_ok()
                }
                None => fs::remove_file(&c.path).is_ok(),
            };
        if done { back += 1 } else { left.push(c.path.clone()) }
    }
    (back, left)
}

/// Что помним между запусками программы.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    pub last_run: BTreeMap<String, u64>,
    /// Отклонённые предложения по режимам.
    pub rejected: BTreeMap<String, Vec<String>>,
    pub run: Option<Run>,
    /// Прошлые запуски, новые впереди.
    pub history: Vec<Run>,
}

impl Memory {
    /// Место для нового запуска: прежний уходит в историю.
    pub fn begin(&mut self, run: Run) {
        if let Some(mut old) = self.run.replace(run) {
            old.steps.clear();
            old.step.clear();
            self.history.insert(0, old);
            self.history.truncate(MAX_HISTORY);
        }
    }

    /// Запуск по id; пустой id — последний.
    pub fn find(&mut self, id: &str) -> Option<&mut Run> {
        if id.is_empty() {
            return self.run.as_mut();
        }
        self.run.iter_mut().chain(self.history.iter_mut()).find(|r| r.id == id)
    }

    pub fn reject(&mut self, mode: &str, title: &str) {
        let list = self.rejected.entry(mode.to_string()).or_default();
        if !list.iter().any(|t| same(t, title)) {
            list.push(title.to_string());
            if list.len() > MAX_REJECTED {
                list.remove(0);
            }
        }
    }
}

fn words(s: &str) -> BTreeSet<String> {
    s.to_lowercase()
        .replace('ё', "е")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        // Грубая основа слова: окончания не делают предложение новым.
        .map(|w| w.chars().take(4).collect())
        .collect()
}

/// Одно и то же предложение другими словами.
pub fn same(a: &str, b: &str) -> bool {
    let (a, b) = (words(a), words(b));
    let common = a.intersection(&b).count();
    let all = a.union(&b).count();
    all > 0 && common * 10 >= all * 7
}

fn cards_from(v: &Value) -> Vec<(String, String, String)> {
    let list = v.as_array().or_else(|| v["cards"].as_array());
    let Some(list) = list else { return Vec::new() };
    list.iter()
        .filter_map(|c| {
            let text = |k: &str| match &c[k] {
                Value::String(s) => s.trim().to_string(),
                Value::Array(a) => a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n"),
                _ => String::new(),
            };
            let title = one_line(&text("title"), 100);
            (!title.is_empty()).then(|| (title, cut(&text("why"), 300), cut(&text("plan"), 1200)))
        })
        .collect()
}

/// Итог из ответа модели и ответ без этого блока.
pub fn extract_verdict(answer: &str) -> (Option<Verdict>, String) {
    let Some(start) = answer.rfind("```maestro-verdict") else { return (None, answer.trim().to_string()) };
    let body = &answer[start + "```maestro-verdict".len()..];
    let Some(end) = body.find("```") else { return (None, answer.trim().to_string()) };
    let rest = format!("{}{}", &answer[..start], &body[end + 3..]).trim().to_string();
    let Ok(v) = serde_json::from_str::<Value>(body[..end].trim()) else { return (None, rest) };
    let text = |v: &Value, max: usize| one_line(v.as_str().unwrap_or(""), max);
    let verdict = Verdict {
        title: text(&v["title"], 160),
        done: v["done"]
            .as_array()
            .map(|a| a.iter().map(|x| text(x, 200)).filter(|x| !x.is_empty()).take(6).collect())
            .unwrap_or_default(),
        check: text(&v["check"], 300),
        left: text(&v["left"], 300),
    };
    ((!verdict.title.is_empty()).then_some(verdict), rest)
}

/// Карточки из ответа модели. Ответ не по форме — карточек нет, и это не беда.
/// Возвращает карточки и ответ без их блока.
pub fn extract_cards(answer: &str) -> (Vec<(String, String, String)>, String) {
    // Блоки ``` с конца: карточки просили в самом низу.
    let parts: Vec<&str> = answer.split("```").collect();
    let mut i = parts.len();
    while i > 1 {
        i -= 1;
        if i % 2 == 0 {
            continue;
        }
        let block = parts[i];
        let body = block.split_once('\n').map_or(block, |x| x.1);
        if let Ok(v) = serde_json::from_str::<Value>(body.trim()) {
            let cards = cards_from(&v);
            if !cards.is_empty() {
                let mut rest = parts[..i].join("```");
                if i + 1 < parts.len() {
                    rest.push_str(&parts[i + 1..].join("```"));
                }
                return (cards, rest.trim().to_string());
            }
        }
    }
    // Без ограды: последний массив в тексте.
    if let Some(end) = answer.rfind(']') {
        for (start, _) in answer[..end].rmatch_indices('[').take(40) {
            if let Ok(v) = serde_json::from_str::<Value>(&answer[start..=end]) {
                let cards = cards_from(&v);
                if !cards.is_empty() {
                    return (cards, answer[..start].trim().to_string());
                }
            }
        }
    }
    (Vec::new(), answer.trim().to_string())
}

/// Три новых карточки без тех, от которых уже отказались.
pub fn make_cards(found: Vec<(String, String, String)>, rejected: &[String]) -> Vec<Card> {
    found
        .into_iter()
        .filter(|(title, ..)| !rejected.iter().any(|r| same(r, title)))
        .take(3)
        .enumerate()
        .map(|(i, (title, why, plan))| Card { id: (i + 1).to_string(), title, why, plan, state: "new".into() })
        .collect()
}

/// Язык отчёта — язык самого задания, а не кнопок программы.
fn task_lang(mode: &Mode, lang: Lang) -> Lang {
    let cyrillic = mode.task.chars().filter(|c| ('а'..='я').contains(&c.to_lowercase().next().unwrap_or(' '))).count();
    if cyrillic > 20 { Lang::parse("ru") } else { lang }
}

/// Случайный номер чата (UUID v4).
pub fn chat_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    // Ключи RandomState — случайные числа от системы.
    let part = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    let (a, b) = (part(), part());
    format!(
        "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
        a >> 32,
        (a >> 16) & 0xffff,
        a & 0xfff,
        0x8000 | (b >> 48) & 0x3fff,
        b & 0xffff_ffff_ffff
    )
}

/// Общий хвост задания: как работать без человека и в каком виде отдать итог.
fn rules(edit: bool, lang: Lang) -> String {
    // Английская строка — метка для чужих хуков, что реплику писал не человек.
    let mut p = String::from("\n\n---\nThis is an automated run of a scheduled task (Maestro).\n");
    p.push_str(if edit {
        lang.t(
            "Ты работаешь сам, человека рядом нет: вопросов не задавай, выбирай самый полезный и обратимый шаг и делай его до конца. Файлы меняй только инструментами Edit и Write: по ним Maestro показывает правки и умеет вернуть их назад. Не удаляй и не переписывай целиком чужие файлы. После правки проверь её: перечитай место или запусти разрешённую команду. Не получилось — скажи прямо.\n",
            "You work alone, nobody is around: do not ask questions, pick the most useful reversible step and finish it. Change files only with Edit and Write: Maestro shows those edits and can undo them. Do not delete or fully rewrite files that are not yours. Check every edit afterwards: read it again or run an allowed command. If it did not work, say so plainly.\n",
        )
    } else {
        lang.t(
            "Ты только читаешь: ничего не меняй.\n",
            "You only read: change nothing.\n",
        )
    });
    p.push_str(lang.t(
        "Отвечай по-русски, простыми словами: отчёт читает человек, а не программист. Сначала сам отчёт. В самом конце добавь два блока строго в таком виде:\n```maestro-verdict\n{\"title\": \"главный итог одной фразой до 90 знаков: что теперь лучше или что нашёл\", \"done\": [\"что именно сделано, до 90 знаков\"], \"check\": \"чем проверено и что показала проверка\", \"left\": \"что не сделано и почему; пусто, если всё\"}\n```\n```maestro-cards\n[{\"title\": \"коротко, что сделать дальше\", \"why\": \"зачем\", \"plan\": \"как\"}]\n```\nВ done пиши только то, что действительно сделал. Предложений не больше трёх; нечего предложить — пустой массив.",
        "Answer in English, in plain words: the report is for a person. The report comes first. At the very end add two blocks strictly in this form:\n```maestro-verdict\n{\"title\": \"the main result in one phrase, up to 90 characters\", \"done\": [\"what exactly was done, up to 90 characters\"], \"check\": \"how it was checked and what the check showed\", \"left\": \"what was not done and why; empty if everything was\"}\n```\n```maestro-cards\n[{\"title\": \"what to do next\", \"why\": \"why\", \"plan\": \"how\"}]\n```\nPut into done only what you really did. At most three suggestions; use an empty array if there is nothing to suggest.",
    ));
    p
}

pub fn prompt(mode: &Mode, rejected: &[String], lang: Lang) -> String {
    let lang = task_lang(mode, lang);
    let mut p = mode.task.clone();
    p.push_str(&rules(mode.edit, lang));
    if !rejected.is_empty() {
        p.push_str(lang.t(
            "\nЭти предложения уже отклонены, не предлагай их снова:\n",
            "\nThese suggestions were already rejected, do not offer them again:\n",
        ));
        for t in rejected.iter().rev().take(50) {
            p.push_str(&format!("- {t}\n"));
        }
    }
    p
}

/// Задание по карточке: человек нажал «Сделать».
pub fn card_prompt(mode: &Mode, card: &Card, lang: Lang) -> String {
    let lang = task_lang(mode, lang);
    format!(
        "{} {}\n{} {}\n{} {}{}",
        lang.t("Сделай это предложение до конца:", "Carry out this suggestion:"),
        card.title,
        lang.t("Зачем:", "Why:"),
        card.why,
        lang.t("Как:", "How:"),
        card.plan,
        rules(true, lang)
    )
}

/// Чат, в котором идёт работа: новый или копия прежнего со всем, что в нём уже прочитано.
pub struct Chat {
    pub id: String,
    pub from: Option<String>,
    pub title: String,
}

/// Ключи запуска. Режим на чтение не получает инструментов записи.
pub fn args(mode: &Mode, chat: &Chat) -> Vec<String> {
    let tools = match (mode.edit, mode.commands.is_empty()) {
        (false, _) => "Read,Glob,Grep",
        (true, true) => "Read,Glob,Grep,Edit,Write",
        (true, false) => "Read,Glob,Grep,Edit,Write,Bash",
    };
    let mut a: Vec<String> = [
        "-p",
        "--output-format",
        "stream-json",
        "--verbose",
        "--session-id",
        &chat.id,
        "--name",
        &chat.title,
        "--strict-mcp-config",
        "--no-chrome",
        "--permission-prompts",
        "none",
        "--permission-mode",
        if mode.edit { "acceptEdits" } else { "plan" },
        "--tools",
        tools,
    ]
    .map(String::from)
    .to_vec();
    if let Some(from) = &chat.from {
        a.extend(["--resume".into(), from.clone(), "--fork-session".into()]);
    }
    if mode.edit && !mode.commands.is_empty() {
        a.push("--allowedTools".into());
        a.extend(mode.commands.iter().map(|c| format!("Bash({c})")));
        // Личные разрешения человека выданы ему, а не режиму без присмотра.
        a.push("--disallowedTools".into());
        a.extend(["git commit", "git push", "git add", "git checkout", "npm install", "npm ci", "npm run", "python3 -c", "mkdir"].map(|c| format!("Bash({c} *)")));
    }
    // Настройки из самой папки не читаем: чужие хуки и разрешения не действуют.
    // Личные настройки остаются — вместе с защитными хуками пользователя.
    a.extend(["--setting-sources".into(), "user".into()]);
    if !mode.model.is_empty() {
        a.extend(["--model".into(), mode.model.clone()]);
    }
    a
}

/// Проекты для режима без своей папки: где недавно работал Claude, затем папки рядом с ними и `~/Projects`.
pub fn projects(recent: &[PathBuf]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let mut add = |p: PathBuf| {
        let known = out.iter().any(|o| o.as_os_str().eq_ignore_ascii_case(p.as_os_str()));
        if !known && p.is_dir() {
            out.push(p);
        }
    };
    recent.iter().filter(|p| home().is_none_or(|h| h != **p)).cloned().for_each(&mut add);
    let mut near: Vec<(SystemTime, PathBuf)> = home()
        .and_then(|h| fs::read_dir(h.join("Projects")).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| !e.file_name().to_string_lossy().starts_with(['_', '.']))
        // Копия рабочей папки (`git worktree`) хранит в `.git` файл, а не папку.
        .filter_map(|e| {
            let git = e.path().join(".git");
            let at = fs::metadata(git.join("index")).and_then(|m| m.modified()).ok()?;
            Some((at, e.path()))
        })
        .collect();
    near.sort_by(|a, b| b.0.cmp(&a.0));
    near.into_iter().map(|(_, p)| p).for_each(&mut add);
    out.truncate(20);
    out
}

/// Где лежит `claude`.
pub fn find_claude(given: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = given {
        return Some(p.to_path_buf());
    }
    let names: &[&str] = if cfg!(windows) { &["claude.exe", "claude.cmd"] } else { &["claude"] };
    let mut dirs: Vec<PathBuf> =
        std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Some(home) = home() {
        dirs.push(home.join(".local/bin"));
    }
    if let Some(data) = std::env::var_os("APPDATA") {
        dirs.push(PathBuf::from(data).join("npm"));
    }
    if cfg!(target_os = "macos") {
        dirs.extend(["/usr/local/bin".into(), "/opt/homebrew/bin".into()]);
    }
    names
        .iter()
        .find_map(|n| dirs.iter().map(|d| d.join(n)).find(|p| p.is_file()))
}

pub fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

pub enum Progress {
    Step(String),
    /// Файл изменён; `before` — каким он был до этой правки (`None` — его не было).
    Changed { change: Change, before: Option<String> },
    Finished(Outcome),
}

pub struct Outcome {
    /// done, failed, stopped.
    pub state: &'static str,
    pub answer: String,
    pub error: String,
}

/// Удачная правка из ответа инструмента Edit или Write.
fn read_change(v: &Value) -> Option<(Change, Option<String>)> {
    let r = &v["tool_use_result"];
    let path = r["filePath"].as_str()?;
    let patch = r["structuredPatch"].as_array()?;
    let created = r["type"] == "create" && r["originalFile"].is_null();
    // Прежний текст неизвестен — вернуть назад нечем, но правку всё равно показываем.
    let before = r["originalFile"].as_str().map(String::from);
    let count = |sign: char| {
        patch.iter().filter_map(|h| h["lines"].as_array()).flatten().filter_map(Value::as_str).filter(|l| l.starts_with(sign)).count()
    };
    let added = if created { r["content"].as_str().map_or(0, |c| c.lines().count()) } else { count('+') };
    let path = PathBuf::from(path);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Some((Change { path, name, created, added, removed: count('-') }, before))
}

/// Одна строка `stream-json`: шаг или итог.
fn read_line(v: &Value, lang: Lang) -> (Option<String>, Option<(bool, String)>) {
    match v["type"].as_str() {
        Some("assistant") => {
            let step = v["message"]["content"].as_array().and_then(|c| {
                c.iter().rev().find_map(|b| match b["type"].as_str() {
                    Some("tool_use") => Some(action(b["name"].as_str().unwrap_or(""), &b["input"], lang)),
                    Some("text") => {
                        let said = b["text"].as_str().unwrap_or("");
                        let said = if said.contains("```maestro-") { "" } else { said };
                        let said = one_line(said.trim_start_matches(['#', '*', '-', ' ']), 160).replace("**", "");
                        Some(if said.is_empty() { lang.t("Пишет отчёт", "Writing the report").to_string() } else { said })
                    }
                    Some("thinking") => Some(lang.t("Думает", "Thinking").to_string()),
                    _ => None,
                })
            });
            (step, None)
        }
        Some("result") => {
            let text = v["result"].as_str().unwrap_or("").to_string();
            let ok = v["subtype"] == "success" && v["is_error"] != true;
            let error = if ok || !text.is_empty() {
                text
            } else {
                v["subtype"].as_str().unwrap_or("error").to_string()
            };
            (None, Some((ok, error)))
        }
        _ => (None, None),
    }
}

/// Запускает режим и докладывает о ходе, пока не кончится, не остановят или не выйдет время.
pub fn execute(
    claude: &Path,
    mode: &Mode,
    chat: &Chat,
    prompt: String,
    stop: Arc<AtomicBool>,
    limit: Duration,
    lang: Lang,
    mut report: impl FnMut(Progress),
) {
    let fail = |error: String| Progress::Finished(Outcome { state: "failed", answer: String::new(), error });
    if !mode.folder.is_dir() {
        let text = lang.t("Нет папки режима:", "Mode folder not found:");
        return report(fail(format!("{text} {}", mode.folder.display())));
    }
    let mut cmd = Command::new(claude);
    cmd.args(args(mode, chat))
        .current_dir(&mode.folder)
        .env(maestro_hook::MODE_ENV, "1")
        .env_remove("CLAUDECODE")
        .env_remove("CLAUDE_CODE_ENTRYPOINT")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let (mut child, tree) = match desktop::spawn_tree(&mut cmd) {
        Ok(x) => x,
        Err(e) => {
            let text = lang.t("Не запустился Claude Code:", "Claude Code did not start:");
            return report(fail(format!("{text} {e}")));
        }
    };
    if let Some(mut stdin) = child.stdin.take() {
        std::thread::spawn(move || {
            let _ = stdin.write_all(prompt.as_bytes());
        });
    }
    let errors = child.stderr.take().map(|mut s| {
        std::thread::spawn(move || {
            let mut all = Vec::new();
            let mut chunk = [0u8; 4096];
            while let Ok(n) = s.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                all.extend_from_slice(&chunk[..n]);
                let extra = all.len().saturating_sub(2000);
                all.drain(..extra);
            }
            String::from_utf8_lossy(&all).trim().to_string()
        })
    });
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    if let Some(stdout) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                let mut line = Vec::new();
                match reader.by_ref().take(MAX_LINE).read_until(b'\n', &mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if tx.send(line).is_err() {
                            break;
                        }
                    }
                }
            }
        });
    }
    let deadline = Instant::now() + limit;
    let mut result: Option<(bool, String)> = None;
    let mut last_step = String::new();
    let mut heard = Instant::now();
    let halted = loop {
        if stop.load(Ordering::SeqCst) {
            break Some(("stopped", String::new()));
        }
        if Instant::now() >= deadline {
            // Уже вышедший процесс не «не уложился»: ПК мог спать, пока мы не смотрели.
            if !matches!(child.try_wait(), Ok(None)) && heard.elapsed() > Duration::from_secs(1) {
                break None;
            }
            if matches!(child.try_wait(), Ok(None)) {
                let text = lang.t("Не уложился в отведённое время, минут:", "Ran out of time, minutes:");
                break Some(("failed", format!("{text} {}", mode.minutes)));
            }
        }
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(line) => {
                heard = Instant::now();
                let Ok(v) = serde_json::from_slice::<Value>(&line) else { continue };
                if let Some((change, before)) = read_change(&v) {
                    report(Progress::Changed { change, before });
                }
                let (step, end) = read_line(&v, lang);
                if let Some(step) = step.filter(|s| *s != last_step) {
                    last_step.clone_from(&step);
                    report(Progress::Step(step));
                }
                if end.is_some() {
                    result = end;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // Процесс вышел, а вывод держит чей-то потомок — не ждём вечно.
                let quiet = heard.elapsed() > Duration::from_secs(3);
                if (result.is_some() || quiet) && matches!(child.try_wait(), Ok(Some(_))) {
                    break None;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                if matches!(child.try_wait(), Ok(Some(_)) | Err(_)) {
                    break None;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    };
    // Убиваем всё дерево в любом случае: хвостов не остаётся.
    tree.kill();
    let status = child.wait();
    drop(tree);
    let outcome = match (halted, result) {
        (Some((state, error)), result) => Outcome { state, answer: result.map(|r| r.1).unwrap_or_default(), error },
        (None, Some((true, answer))) => Outcome { state: "done", answer, error: String::new() },
        (None, Some((false, error))) => Outcome { state: "failed", answer: String::new(), error: cut(&error, 400) },
        (None, None) => {
            let mut error = errors.and_then(|h| h.join().ok()).unwrap_or_default();
            if error.is_empty() {
                error = format!("claude: {}", status.map(|s| s.to_string()).unwrap_or_default());
            }
            Outcome { state: "failed", answer: String::new(), error: cut(&error, 400) }
        }
    };
    report(Progress::Finished(outcome));
}

/// Пишет отчёт `Отчёты/ГГГГ-ММ-ДД <режим>.md`, не затирая прежние.
pub fn save_report(modes_dir: &Path, mode: &Mode, run: &Run, body: &str, lang: Lang) -> std::io::Result<PathBuf> {
    let dir = if modes_dir.join(REPORTS).exists() {
        modes_dir.join(REPORTS)
    } else if modes_dir.join(REPORTS_EN).exists() || lang == Lang::En {
        modes_dir.join(REPORTS_EN)
    } else {
        modes_dir.join(REPORTS)
    };
    fs::create_dir_all(&dir)?;
    let safe: String = mode
        .name
        .chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { '-' } else { c })
        .collect();
    let base = format!("{} {}", desktop::today(), safe.trim().trim_end_matches('.'));
    let mut path = dir.join(format!("{base}.md"));
    let mut n = 2;
    while path.exists() && n < 1000 {
        path = dir.join(format!("{base} {n}.md"));
        n += 1;
    }
    let result = lang.t("Итог", "Result");
    let check = lang.t("Проверка", "Check");
    let left = lang.t("Осталось", "Left");
    let changed = lang.t("Изменённые файлы", "Changed files");
    let new_file = lang.t("новый", "new");
    let suggestions = lang.t("Предложения", "Suggestions");
    let mut text = format!("# {} — {}\n\n", mode.name, desktop::today());
    if let Some(v) = &run.verdict {
        text.push_str(&format!("**{result}:** {}\n\n", v.title));
        for d in &v.done {
            text.push_str(&format!("- {d}\n"));
        }
        if !v.done.is_empty() {
            text.push('\n');
        }
        for (name, line) in [(check, &v.check), (left, &v.left)] {
            if !line.is_empty() {
                text.push_str(&format!("**{name}:** {line}\n\n"));
            }
        }
    }
    if !run.changes.is_empty() {
        text.push_str(&format!("**{changed}:**\n\n"));
        for c in &run.changes {
            text.push_str(&format!("- `{}` (+{} −{}{})\n", c.path.display(), c.added, c.removed, if c.created { format!(", {new_file}") } else { String::new() }));
        }
        text.push('\n');
    }
    text.push_str(&format!("{}\n", cut(body, MAX_REPORT)));
    if !run.cards.is_empty() {
        text.push_str(&format!("\n## {suggestions}\n\n"));
        for c in &run.cards {
            text.push_str(&format!("- **{}** — {}\n  {}\n", c.title, c.why, c.plan.replace('\n', "\n  ")));
        }
    }
    fs::write(&path, text)?;
    Ok(path)
}

pub fn modes_json(modes: &[Mode], memory: &Memory) -> Value {
    let list: Vec<Value> = modes
        .iter()
        .map(|m| {
            let mut o = json!({"id": m.id, "name": m.name, "icon": m.icon, "about": m.about, "color": m.color,
                "access": if m.edit { "edit" } else { "read" }, "minutes": m.minutes, "pick": !m.folder.is_dir()});
            if let Some(t) = memory.last_run.get(&m.id) {
                o["lastRun"] = json!(t);
            }
            o
        })
        .collect();
    let mut out = json!({"type": "modes", "list": list});
    if let Some(run) = &memory.run {
        let mut r = run_json(run);
        r["steps"] = json!(run.steps);
        r["cards"] = json!(run.cards);
        out["run"] = r;
    }
    out["history"] = memory.history.iter().map(run_json).collect();
    out
}

fn run_json(run: &Run) -> Value {
    let mut r = json!({"id": run.id, "mode": run.mode, "name": run.name, "task": run.task, "state": run.state,
        "startedAt": run.started_at, "finishedAt": run.finished_at, "step": run.step, "session": run.session,
        "changes": run.changes, "undone": run.undone, "seen": run.seen});
    if let Some(v) = &run.verdict {
        r["verdict"] = json!(v);
    }
    if !run.report.is_empty() {
        r["report"] = json!(run.report);
    }
    if !run.error.is_empty() {
        r["error"] = json!(run.error);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn head_and_access() {
        let m = parse_mode("Ревизия", "---\nname: Ревизия\nfolder: C:\\p\naccess: READ\nminutes: 9999\nmodel: haiku\n---\nПосмотри.\n");
        let m = m.expect("режим");
        assert!(!m.edit && m.minutes == 240 && m.model == "haiku" && m.task == "Посмотри.");
        let chat = Chat { id: chat_id(), from: None, title: "Ревизия".into() };
        let line = args(&m, &chat).join(" ");
        assert!(line.contains("--permission-mode plan --tools Read,Glob,Grep --setting-sources user --model haiku"), "{line}");
        assert!(line.contains(&format!("--session-id {} --name Ревизия", chat.id)) && !line.contains("--no-session-persistence"), "{line}");
        let m = parse_mode("x", "---\naccess: edit\ncommands: node \"99 Система/find.js\" *; *; node *; rm\n---\nt").expect("режим");
        assert_eq!(m.commands, ["node \"99 Система/find.js\" *"]);
        let line = args(&m, &Chat { from: Some("старый".into()), ..chat }).join(" ");
        assert!(line.contains("Edit,Write,Bash --resume старый --fork-session --allowedTools Bash(node \"99 Система/find.js\" *) --disallowedTools"), "{line}");
        let bad = parse_mode("x", "---\nmodel: --dangerously-skip-permissions\naccess: full\ncolor: red\n---\nt").expect("режим");
        assert!(!bad.edit && bad.model.is_empty() && bad.color == "#7c9cff");
        assert!(parse_mode("x", "просто заметка").is_none());
    }

    #[test]
    fn cards_survive_any_answer() {
        let ok = "Отчёт.\n\n```maestro-cards\n[{\"title\":\"A\",\"why\":\"b\",\"plan\":[\"c\",\"d\"]}]\n```\n";
        let (c, body) = extract_cards(ok);
        assert_eq!((c.len(), body.as_str()), (1, "Отчёт."));
        assert_eq!(c[0].2, "c\nd");
        assert_eq!(extract_cards("Текст [1] и всё: [{\"title\": \"T\"}]").0.len(), 1);
        for garbage in ["", "```json\n{oops\n```", "[[[[", "нет карточек", "```maestro-cards\n[]\n```", "[1,2,3]"] {
            assert!(extract_cards(garbage).0.is_empty(), "{garbage}");
        }
        let many = (0..5).map(|i| (format!("Дело номер {i} особое{i}"), String::new(), String::new())).collect();
        assert_eq!(make_cards(many, &[]).len(), 3);
    }

    #[test]
    fn chat_ids_are_uuids() {
        let (a, b) = (chat_id(), chat_id());
        assert_ne!(a, b);
        let parts: Vec<usize> = a.split('-').map(str::len).collect();
        assert_eq!(parts, [8, 4, 4, 4, 12], "{a}");
        assert!(a.as_bytes()[14] == b'4' && b"89ab".contains(&a.as_bytes()[19]), "{a}");
    }

    #[test]
    fn verdict_from_answer() {
        let answer = "Отчёт.\n\n```maestro-verdict\n{\"title\":\"Стало лучше\",\"done\":[\"раз\",\"\"],\"check\":\"тест\"}\n```\n```maestro-cards\n[{\"title\":\"A\"}]\n```";
        let (v, rest) = extract_verdict(answer);
        let v = v.expect("итог");
        assert_eq!((v.title.as_str(), v.done.len(), v.left.as_str()), ("Стало лучше", 1, ""));
        assert_eq!(extract_cards(&rest).0.len(), 1);
        for bad in ["", "Отчёт", "```maestro-verdict\n{oops\n```", "```maestro-verdict\n{}\n```", "```maestro-verdict"] {
            assert!(extract_verdict(bad).0.is_none(), "{bad}");
        }
    }

    #[test]
    fn undo_returns_only_untouched_files() {
        let dir = std::env::temp_dir().join(format!("maestro-undo-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = |n: &str, text: &str| {
            let p = dir.join(n);
            fs::write(&p, text).unwrap();
            p
        };
        let (a, b, c) = (file("a.md", "раз\r\nДВА\r\n"), file("b.md", "новый"), file("c.md", "режим"));
        let copy = |p: &PathBuf, before: Option<&str>| Copy { path: p.clone(), before: before.map(String::from), after: print(p) };
        let copies = [copy(&a, Some("раз\nдва\n")), copy(&b, None), copy(&c, Some("было"))];
        fs::write(&c, "человек поправил").unwrap();
        let (back, left) = undo(&copies);
        assert_eq!((back, left), (2, vec![c.clone()]));
        assert_eq!(fs::read_to_string(&a).unwrap(), "раз\r\nдва\r\n");
        assert!(!b.exists() && fs::read_to_string(&c).unwrap() == "человек поправил");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejected_stays_rejected() {
        assert!(same("Убрать лишние перерисовки", "убрать лишнюю перерисовку!"));
        assert!(!same("Убрать лишние перерисовки", "Добавить тесты"));
        let found = vec![("Убрать лишнюю перерисовку".into(), String::new(), String::new())];
        assert!(make_cards(found, &["Убрать лишние перерисовки".into()]).is_empty());
    }

    #[test]
    fn report_headings_follow_language_and_keep_legacy_folder() {
        let base = std::env::temp_dir().join(format!("maestro-report-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let mode = parse_mode("review", "---\nname: Review\n---\nCheck.\n").expect("mode");
        let run = Run {
            verdict: Some(Verdict {
                title: "Better".into(),
                done: vec!["Done".into()],
                check: "Tests".into(),
                left: String::new(),
            }),
            changes: vec![Change { path: PathBuf::from("a.rs"), created: true, added: 2, removed: 1, ..Default::default() }],
            cards: vec![Card { id: "1".into(), title: "Next".into(), why: "Why".into(), plan: "How".into(), state: "new".into() }],
            ..Default::default()
        };
        let en_dir = base.join("en");
        let path = save_report(&en_dir, &mode, &run, "Body", Lang::En).unwrap();
        assert!(path.starts_with(en_dir.join(REPORTS_EN)), "{}", path.display());
        let en = fs::read_to_string(&path).unwrap();
        assert!(!en.chars().any(|c| ('а'..='я').contains(&c.to_lowercase().next().unwrap_or(' ')) || matches!(c, 'ё' | 'Ё' | 'А'..='Я')), "{en}");
        assert!(en.contains("**Result:** Better") && en.contains("**Check:** Tests") && en.contains("**Changed files:**"));
        assert!(en.contains(", new") && en.contains("## Suggestions") && !en.contains("**Left:**"));
        let ru_dir = base.join("ru");
        let path = save_report(&ru_dir, &mode, &run, "Тело", Lang::Ru).unwrap();
        assert!(path.starts_with(ru_dir.join(REPORTS)), "{}", path.display());
        let ru = fs::read_to_string(&path).unwrap();
        assert!(ru.contains("**Итог:** Better") && ru.contains("**Проверка:** Tests") && ru.contains("**Изменённые файлы:**"));
        assert!(ru.contains(", новый") && ru.contains("## Предложения"));
        // Старая папка «Отчёты» не переименовывается, даже если язык английский.
        let legacy = base.join("legacy");
        fs::create_dir_all(legacy.join(REPORTS)).unwrap();
        let path = save_report(&legacy, &mode, &run, "Body", Lang::En).unwrap();
        assert!(path.starts_with(legacy.join(REPORTS)), "{}", path.display());
        let _ = fs::remove_dir_all(&base);
    }
}
