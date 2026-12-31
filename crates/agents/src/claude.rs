//! Подключение к Claude Code: дописать свои хуки в settings.json и убрать их.
//! Чужое не трогаем; отключение возвращает файл побайтно.

use crate::jsonc::{self, Node};
use crate::text::Lang;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const MARK: &str = "maestro-hook";
const MAX_SETTINGS: u64 = 4 * 1024 * 1024;
const BOM: &str = "\u{feff}";

/// Наблюдение — в фоне, Claude не ждёт.
pub const WATCHED: [&str; 11] = [
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "Notification",
    "SubagentStart",
    "SubagentStop",
    "Stop",
    "StopFailure",
    "SessionEnd",
];

pub struct Target {
    /// Файл настроек Claude Code.
    pub settings: PathBuf,
    /// Полный путь к maestro-hook.
    pub hook: PathBuf,
    /// Папка данных Maestro: здесь помним, что сделали.
    pub data: PathBuf,
    pub pipe: Option<String>,
}

/// Что было до нас и что мы записали.
#[derive(Serialize, Deserialize)]
struct Manifest {
    settings: PathBuf,
    existed: bool,
    original: Vec<u8>,
    written: Vec<u8>,
    backup: Option<PathBuf>,
}

pub struct Plan {
    original: Option<Vec<u8>>,
    result: Vec<u8>,
    pub preview: String,
    pub status_line: bool,
    pub connected: bool,
}

fn slashes(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

fn args(t: &Target, mode: &str) -> Vec<String> {
    let mut a = vec![mode.to_string()];
    if let Some(p) = &t.pipe {
        a.extend(["--pipe".into(), p.clone()]);
    }
    a
}

/// Блок для одного события.
pub fn entry(t: &Target, event: &str) -> Value {
    let mut h = json!({"type": "command", "command": slashes(&t.hook), "args": args(t, "hook")});
    if event == "PermissionRequest" {
        h["timeout"] = json!(600);
    } else {
        // У Interrupt `async` не действует, он и так короткий. Stop отвечает сразу:
        // если человек написал чату из Maestro, чат прочитает это и продолжит.
        if event != "Interrupt" && event != "Stop" {
            h["async"] = json!(true);
        }
        h["timeout"] = json!(5);
    }
    json!({"hooks": [h]})
}

pub fn events() -> impl Iterator<Item = &'static str> {
    WATCHED.iter().copied().chain(["Interrupt", "PermissionRequest"])
}

fn status_line(t: &Target) -> Value {
    let path = slashes(&t.hook);
    let tail = args(t, "statusline").join(" ");
    let bash = cfg!(unix)
        || ["ProgramFiles", "ProgramW6432", "LocalAppData"]
            .iter()
            .filter_map(std::env::var_os)
            .any(|d| {
                let d = PathBuf::from(d);
                d.join("Git/bin/bash.exe").exists() || d.join("Programs/Git/bin/bash.exe").exists()
            });
    // Без Git Bash строку выполняет PowerShell, ему перед путём в кавычках нужен «&».
    let command = if bash { format!("\"{path}\" {tail}") } else { format!("& \"{path}\" {tail}") };
    json!({"type": "command", "command": command})
}

fn is_helper(path: &str) -> bool {
    let name = crate::text::file_name(path);
    name == MARK || name.eq_ignore_ascii_case("maestro-hook.exe")
}

/// Наш обработчик — тот, что запускает именно maestro-hook, а не просто
/// упоминает его.
fn ours(handler: &Value) -> bool {
    let Some(command) = handler["command"].as_str() else { return false };
    if let Some(args) = handler["args"].as_array() {
        return is_helper(command) && args.first().is_some_and(|a| a == "hook" || a == "statusline");
    }
    // Строка состояния: `"путь" statusline` или `& "путь" statusline`.
    let line = command.trim().trim_start_matches('&').trim_start();
    let Some((program, rest)) = line.strip_prefix('"').and_then(|l| l.split_once('"')) else { return false };
    is_helper(program) && rest.split_whitespace().next() == Some("statusline")
}

fn group_ours(group: &Value) -> bool {
    group["hooks"].as_array().is_some_and(|h| h.iter().any(ours))
}

fn any_ours(v: &Value) -> bool {
    ours(&v["statusLine"])
        || v["hooks"].as_object().is_some_and(|events| {
            events.values().any(|list| list.as_array().is_some_and(|g| g.iter().any(group_ours)))
        })
}

/// Есть ли в файле наши записи. Нечитаемый файл — не наш.
fn has_ours(bytes: &[u8], lang: Lang) -> bool {
    open_text(bytes, lang).is_ok_and(|(_, _, clean)| jsonc::parse(&clean, lang).is_ok_and(|v| any_ours(&v)))
}

/// Разделы, которые были в файле до нас: пустыми их не убираем.
fn keys_before(original: &[u8], lang: Lang) -> Vec<String> {
    let Ok((_, _, clean)) = open_text(original, lang) else { return Vec::new() };
    let Ok(v) = jsonc::parse(&clean, lang) else { return Vec::new() };
    let Some(hooks) = v["hooks"].as_object() else { return Vec::new() };
    std::iter::once("hooks".to_string()).chain(hooks.keys().cloned()).collect()
}

fn broken(lang: Lang, what: &str) -> String {
    format!(
        "{} {what}",
        lang.t(
            "Файл настроек Claude Code не тронут:",
            "The Claude Code settings file was left untouched:"
        )
    )
}

/// Текст файла без BOM и он же без комментариев. Пустой файл — `{}`.
fn open_text(bytes: &[u8], lang: Lang) -> Result<(bool, String, String), String> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| broken(lang, lang.t("он не в UTF-8.", "it is not UTF-8.")))?;
    let (bom, text) = match text.strip_prefix(BOM) {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let text = if text.trim().is_empty() { "{}".to_string() } else { text.to_string() };
    let clean = jsonc::blank_comments(&text);
    let value = jsonc::parse(&clean, lang).map_err(|at| {
        broken(lang, &format!("{} {at}.", lang.t("в нём ошибка JSON,", "it has a JSON error,")))
    })?;
    if !value.is_object() {
        return Err(broken(lang, lang.t("внутри не объект JSON.", "it is not a JSON object.")));
    }
    Ok((bom, text, clean))
}

/// Убирает только наши обработчики; опустевшие после этого блоки — тоже.
fn strip(mut text: String, keep_empty: &[String]) -> String {
    loop {
        let clean = jsonc::blank_comments(&text);
        let root = jsonc::root(&clean);
        match find_ours(&clean, root) {
            Some((node, index)) => text = jsonc::remove(&text, &clean, node, index),
            None => break,
        }
    }
    // Пустые списки и объект hooks, которых до нас не было.
    loop {
        let clean = jsonc::blank_comments(&text);
        let root = jsonc::root(&clean);
        let top = jsonc::items(&clean, root);
        let Some(hooks_at) = top.iter().position(|i| i.key.as_deref() == Some("hooks")) else { break };
        let hooks = top[hooks_at].value;
        let list = jsonc::items(&clean, hooks);
        let empty = list.iter().position(|i| {
            events().any(|e| Some(e) == i.key.as_deref())
                && jsonc::items(&clean, i.value).is_empty()
                && !keep_empty.iter().any(|k| Some(k.as_str()) == i.key.as_deref())
        });
        if let Some(i) = empty {
            text = jsonc::remove(&text, &clean, hooks, i);
        } else if list.is_empty() && !keep_empty.iter().any(|k| k == "hooks") {
            text = jsonc::remove(&text, &clean, root, hooks_at);
        } else {
            break;
        }
    }
    text
}

/// Где лежит следующий наш элемент: контейнер и номер в нём.
fn find_ours(clean: &str, root: Node) -> Option<(Node, usize)> {
    let value = |n: Node| serde_json::from_str::<Value>(&clean[n.start..n.end]).unwrap_or(Value::Null);
    for (i, item) in jsonc::items(clean, root).iter().enumerate() {
        if item.key.as_deref() == Some("statusLine") && ours(&value(item.value)) {
            return Some((root, i));
        }
    }
    let hooks = jsonc::member(clean, root, "hooks")?;
    for event in jsonc::items(clean, hooks) {
        for (i, group) in jsonc::items(clean, event.value).iter().enumerate() {
            let Some(handlers) = jsonc::member(clean, group.value, "hooks") else { continue };
            let list = jsonc::items(clean, handlers);
            let mine = list.iter().filter(|h| ours(&value(h.value))).count();
            if mine == 0 {
                continue;
            }
            if mine == list.len() {
                return Some((event.value, i));
            }
            let at = list.iter().position(|h| ours(&value(h.value)))?;
            return Some((handlers, at));
        }
    }
    None
}

/// Дописывает хуки в текст без наших блоков.
fn add(mut text: String, t: &Target, lang: Lang) -> Result<(String, bool), String> {
    let wrong = |what: &str| {
        broken(lang, &format!("{what} {}", lang.t("устроено не так, как ожидается.", "has an unexpected shape.")))
    };
    for event in events() {
        let clean = jsonc::blank_comments(&text);
        let style = jsonc::style(&text);
        let root = jsonc::root(&clean);
        let block = entry(t, event);
        text = match jsonc::member(&clean, root, "hooks") {
            None => {
                let value = json!({ event: [block] });
                jsonc::append(&text, &clean, root, Some("hooks"), &value, &style)
            }
            Some(hooks) => {
                if clean.as_bytes()[hooks.start] != b'{' {
                    return Err(wrong("hooks"));
                }
                match jsonc::member(&clean, hooks, event) {
                    None => jsonc::append(&text, &clean, hooks, Some(event), &json!([block]), &style),
                    Some(list) if clean.as_bytes()[list.start] == b'[' => {
                        jsonc::append(&text, &clean, list, None, &block, &style)
                    }
                    Some(_) => return Err(wrong(&format!("hooks.{event}"))),
                }
            }
        };
    }
    let clean = jsonc::blank_comments(&text);
    let root = jsonc::root(&clean);
    let free = jsonc::member(&clean, root, "statusLine").is_none();
    if free {
        let style = jsonc::style(&text);
        text = jsonc::append(&text, &clean, root, Some("statusLine"), &status_line(t), &style);
    }
    Ok((text, free))
}

/// Строки, которых не было в старом тексте (для показа человеку).
fn added_lines(old: &str, new: &str) -> String {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    if a.len() * b.len() > 4_000_000 {
        return b.join("\n");
    }
    let mut lcs = vec![vec![0u32; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            lcs[i][j] = if a[i] == b[j] { lcs[i + 1][j + 1] + 1 } else { lcs[i + 1][j].max(lcs[i][j + 1]) };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut out = String::new();
    while j < b.len() {
        if i < a.len() && a[i] == b[j] {
            i += 1;
            j += 1;
        } else if i < a.len() && lcs[i + 1][j] >= lcs[i][j + 1] {
            i += 1;
        } else {
            out.push_str(&format!("{:>4} + {}\n", j + 1, b[j]));
            j += 1;
        }
    }
    out
}

fn read(path: &Path, lang: Lang) -> Result<Option<Vec<u8>>, String> {
    match fs::metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(broken(lang, &e.to_string())),
        Ok(m) if m.len() > MAX_SETTINGS => Err(broken(lang, lang.t("он слишком большой.", "it is too large."))),
        Ok(_) => fs::read(path).map(Some).map_err(|e| broken(lang, &e.to_string())),
    }
}

/// Запись через временный файл рядом: оборванной половины не бывает.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let real = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if let Some(dir) = real.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut tmp = real.clone().into_os_string();
    tmp.push(".maestro-tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, bytes)?;
    if let Ok(meta) = fs::metadata(&real) {
        let _ = fs::set_permissions(&tmp, meta.permissions());
    }
    fs::rename(&tmp, &real).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

fn manifest_path(t: &Target) -> PathBuf {
    t.data.join("claude.json")
}

fn load_manifest(t: &Target) -> Option<Manifest> {
    let m: Manifest = serde_json::from_slice(&fs::read(manifest_path(t)).ok()?).ok()?;
    (m.settings == t.settings).then_some(m)
}

/// Всё наше уже на месте и ровно такое, каким было бы записано сейчас.
fn up_to_date(v: &Value, t: &Target) -> bool {
    let hooks_ok = events().all(|e| {
        let want = entry(t, e);
        v["hooks"][e].as_array().is_some_and(|groups| {
            let mine: Vec<&Value> = groups.iter().filter(|g| group_ours(g)).collect();
            mine.len() == 1 && *mine[0] == want
        })
    });
    let line = &v["statusLine"];
    hooks_ok && !line.is_null() && (!ours(line) || *line == status_line(t))
}

/// Что изменится при подключении. Ничего не пишет.
pub fn plan(t: &Target, lang: Lang) -> Result<Plan, String> {
    let original = read(&t.settings, lang)?;
    let empty = original.as_deref().is_none_or(|b| {
        let s = String::from_utf8_lossy(b);
        s.trim_start_matches(BOM).trim().is_empty()
    });
    let (bom, text, clean) = open_text(original.as_deref().unwrap_or(b""), lang)?;
    let had = jsonc::parse(&clean, lang).is_ok_and(|v| any_ours(&v));
    if had && jsonc::parse(&clean, lang).is_ok_and(|v| up_to_date(&v, t)) {
        let result = original.clone().unwrap_or_default();
        let status_line = jsonc::parse(&clean, lang).is_ok_and(|v| ours(&v["statusLine"]));
        return Ok(Plan { original, result, preview: String::new(), status_line, connected: true });
    }
    // Если наши блоки уже есть, сначала убираем их: повторное подключение не удваивает.
    let before = load_manifest(t).map(|m| keys_before(&m.original, lang)).unwrap_or_default();
    let base = if had { strip(text.clone(), &before) } else { text.clone() };
    let (new, status_line) = if empty {
        let style = jsonc::style("");
        let mut hooks = serde_json::Map::new();
        for e in events() {
            hooks.insert(e.into(), json!([entry(t, e)]));
        }
        let all = json!({"hooks": hooks, "statusLine": self::status_line(t)});
        (format!("{}\n", jsonc::pretty(&all, &style, "")), true)
    } else {
        add(base, t, lang)?
    };
    // Последняя проверка: то, что пишем, должно читаться.
    jsonc::parse(&jsonc::blank_comments(&new), lang).map_err(|at| broken(lang, &at))?;
    let preview = added_lines(if empty { "" } else { &text }, &new);
    let mut result = Vec::new();
    if bom {
        result.extend_from_slice(BOM.as_bytes());
    }
    result.extend_from_slice(new.as_bytes());
    Ok(Plan { original, result, preview, status_line, connected: false })
}

/// Подключает. Возвращает план и копию прежнего файла.
pub fn connect(t: &Target, lang: Lang) -> Result<(Plan, Option<PathBuf>), String> {
    if !t.hook.is_file() {
        return Err(format!(
            "{} {}",
            lang.t("Не найден помощник", "Helper not found:"),
            t.hook.display()
        ));
    }
    let p = plan(t, lang)?;
    let old = load_manifest(t);
    if p.original.as_deref() == Some(p.result.as_slice()) {
        let backup = old.and_then(|m| m.backup);
        return Ok((p, backup));
    }
    let fail = |e: io::Error| format!("{} {e}", lang.t("Не удалось записать настройки:", "Could not write settings:"));
    let backup = match &p.original {
        Some(bytes) => {
            let mut name = t.settings.clone().into_os_string();
            name.push(format!(".maestro-backup-{}", maestro_hook::now_ms()));
            let path = PathBuf::from(name);
            fs::write(&path, bytes).map_err(fail)?;
            Some(path)
        }
        None => None,
    };
    // Что считать «прежним»: файл без наших следов.
    let before = old.as_ref().map(|m| keys_before(&m.original, lang)).unwrap_or_default();
    let (existed, original) = match (old, &p.original) {
        (Some(m), Some(now)) if *now == m.written => (m.existed, m.original),
        (_, Some(now)) => {
            let text = String::from_utf8_lossy(now);
            let clean = match text.strip_prefix(BOM) {
                _ if !has_ours(now, lang) => now.clone(),
                Some(rest) => format!("{BOM}{}", strip(rest.to_string(), &before)).into_bytes(),
                None => strip(text.to_string(), &before).into_bytes(),
            };
            (true, clean)
        }
        (_, None) => (false, Vec::new()),
    };
    let manifest = Manifest {
        settings: t.settings.clone(),
        existed,
        original,
        written: p.result.clone(),
        backup: backup.clone(),
    };
    fs::create_dir_all(&t.data).map_err(fail)?;
    write_atomic(&manifest_path(t), &serde_json::to_vec(&manifest).map_err(|e| e.to_string())?).map_err(fail)?;
    write_atomic(&t.settings, &p.result).map_err(fail)?;
    Ok((p, backup))
}

/// Убирает своё. Если файл с подключения не меняли — он станет прежним побайтно.
pub fn disconnect(t: &Target, lang: Lang) -> Result<(), String> {
    let fail = |e: io::Error| format!("{} {e}", lang.t("Не удалось записать настройки:", "Could not write settings:"));
    let manifest = load_manifest(t);
    let Some(now) = read(&t.settings, lang)? else {
        let _ = fs::remove_file(manifest_path(t));
        return Ok(());
    };
    match &manifest {
        Some(m) if m.written == now => {
            if m.existed {
                write_atomic(&t.settings, &m.original).map_err(fail)?;
            } else {
                fs::remove_file(&t.settings).map_err(fail)?;
            }
        }
        _ => {
            let (bom, text, clean) = open_text(&now, lang)?;
            if jsonc::parse(&clean, lang).is_ok_and(|v| any_ours(&v)) {
                let before = manifest.as_ref().map(|m| keys_before(&m.original, lang)).unwrap_or_default();
                let out = strip(text, &before);
                jsonc::parse(&jsonc::blank_comments(&out), lang).map_err(|at| broken(lang, &at))?;
                let mut bytes = if bom { BOM.as_bytes().to_vec() } else { Vec::new() };
                bytes.extend_from_slice(out.as_bytes());
                write_atomic(&t.settings, &bytes).map_err(fail)?;
            }
        }
    }
    let _ = fs::remove_file(manifest_path(t));
    Ok(())
}

/// Есть ли в настройках записи именно этой копии программы.
pub fn mine(t: &Target, lang: Lang) -> Result<bool, String> {
    Ok(read(&t.settings, lang)?.is_some_and(|b| String::from_utf8_lossy(&b).contains(&slashes(&t.hook))))
}

/// После обновления программы её записи могли стать старыми: переписываем только их.
pub fn refresh(t: &Target, lang: Lang) -> Result<bool, String> {
    // Записи другой копии программы (пробная сборка рядом с установленной) не трогаем.
    if !mine(t, lang)? || !is_connected(t) || plan(t, lang)?.connected {
        return Ok(false);
    }
    connect(t, lang).map(|_| true)
}

/// Есть ли в настройках наши хуки.
pub fn is_connected(t: &Target) -> bool {
    read(&t.settings, Lang::Ru).ok().flatten().is_some_and(|bytes| has_ours(&bytes, Lang::Ru))
}
