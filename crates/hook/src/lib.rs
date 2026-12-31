//! Общая часть хука и программы: формат сообщений, канал, опасные команды.
//! Всё, что приходит из Claude Code, — чужие данные: только обрезается и читается.

pub mod danger;
#[cfg(windows)]
pub mod guard;
pub mod pipe;
pub mod procs;

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::hash::{Hash, Hasher};
use std::io::{self, Read, Write};
use std::time::{SystemTime, UNIX_EPOCH};

/// Предел входа от Claude Code.
pub const MAX_INPUT: usize = 16 * 1024 * 1024;
/// Предел одного сообщения в канале (после обрезки строк).
pub const MAX_FRAME: usize = 2 * 1024 * 1024;
/// Сколько хук ждёт ответа человека. Меньше `timeout` в настройках (600 с).
pub const WAIT_SECS: u64 = 590;
/// Переменная окружения запусков самого Maestro: такие сеансы хук не показывает.
pub const MODE_ENV: &str = "MAESTRO_MODE";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Proc {
    pub pid: u32,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    /// "event" или "statusline".
    pub kind: String,
    /// Когда запустился хук, мс: по этому отличаются опоздавшие события.
    pub at: u64,
    /// Ждёт ли хук решения человека.
    pub wait: bool,
    #[serde(default)]
    pub procs: Vec<Proc>,
    #[serde(default)]
    pub danger: bool,
    #[serde(default)]
    pub input_hash: String,
    pub event: Value,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Reply {
    /// "ok" (получено), "allow", "deny", "always", "pass", "say" (слова человека при Stop).
    pub decision: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<Map<String, Value>>,
}

impl Reply {
    pub fn of(decision: &str) -> Reply {
        Reply { decision: decision.into(), ..Reply::default() }
    }
}

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub fn write_frame(w: &mut impl Write, value: &impl Serialize) -> io::Result<()> {
    let body = serde_json::to_vec(value)?;
    if body.len() > MAX_FRAME {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "frame too big"));
    }
    let mut out = Vec::with_capacity(body.len() + 4);
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    w.write_all(&out)?;
    w.flush()
}

pub fn read_frame<T: for<'a> Deserialize<'a>>(r: &mut impl Read) -> io::Result<T> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len) as usize;
    if len > MAX_FRAME {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "frame too big"));
    }
    let mut body = vec![0u8; len];
    r.read_exact(&mut body)?;
    Ok(serde_json::from_slice(&body)?)
}

/// Начало и конец длинной строки: хвост команды тоже важен.
pub fn clip_middle(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max {
        return s.to_string();
    }
    let head = max * 2 / 3;
    let tail = max.saturating_sub(head + 3);
    let mut out: String = s.chars().take(head).collect();
    out.push_str(" … ");
    out.extend(s.chars().skip(n - tail));
    out
}

/// Столько знаков команды человек видит целиком.
pub const MAX_SHOWN: usize = 8000;

/// Уменьшает чужой JSON до безопасного размера.
pub fn trim(v: &Value, depth: usize) -> Value {
    match v {
        Value::String(s) => Value::String(clip_middle(s, MAX_SHOWN)),
        Value::Array(_) | Value::Object(_) if depth > 8 => Value::Null,
        Value::Array(a) => Value::Array(a.iter().take(40).map(|x| trim(x, depth + 1)).collect()),
        Value::Object(o) => Value::Object(
            o.iter().take(40).map(|(k, x)| (clip_middle(k, 200), trim(x, depth + 1))).collect(),
        ),
        other => other.clone(),
    }
}

/// Одинаковый вход инструмента — одинаковая метка (в пределах одной сборки).
pub fn input_hash(input: &Value) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    input.to_string().hash(&mut h);
    format!("{:016x}", h.finish())
}

/// Ждёт ли это событие ответа человека.
pub fn needs_answer(event: &Value) -> bool {
    event["hook_event_name"] == "PermissionRequest" && event["session_id"].is_string()
}

/// Claude собрался закончить ответ: сейчас ему можно передать слова человека.
pub fn is_stop(event: &Value) -> bool {
    event["hook_event_name"] == "Stop" && event["session_id"].is_string()
}

/// Слова человека из Maestro: Claude прочитает их и продолжит вместо того, чтобы закончить.
pub fn stop_output(reply: &Reply) -> Option<String> {
    let text = reply.message.as_deref().map(str::trim).filter(|m| !m.is_empty())?;
    (reply.decision == "say").then(|| json!({"decision": "block", "reason": text}).to_string())
}

pub fn build_request(kind: &str, raw: &Value, at: u64, procs: Vec<Proc>) -> Request {
    let tool = raw["tool_name"].as_str().unwrap_or("");
    let input = &raw["tool_input"];
    let has_input = !input.is_null();
    Request {
        kind: kind.into(),
        at,
        wait: kind == "event" && needs_answer(raw),
        procs,
        danger: has_input && danger::is_dangerous(tool, input),
        input_hash: if has_input { input_hash(input) } else { String::new() },
        event: trim(raw, 0),
    }
}

/// Можно ли запомнить правило для командной строки: точная безобидная команда
/// или подстановка только за программой из короткого списка читающих и проверяющих.
fn safe_rule(content: &str) -> bool {
    let c = content.trim();
    let (prefix, open) = match c.strip_suffix(":*").or_else(|| c.strip_suffix(" *")) {
        Some(p) => (p.trim(), true),
        None => (c, false),
    };
    if prefix.is_empty() || prefix.contains('*') || danger::command(prefix) {
        return false;
    }
    let mut words = prefix.split_whitespace();
    let (first, second, third) = (words.next().unwrap_or(""), words.next(), words.next());
    !open
        || match first {
            "ls" | "cat" | "grep" | "rg" | "pwd" | "head" | "tail" | "wc" | "dir" | "pytest" | "Get-ChildItem"
            | "Get-Content" | "Select-String" => true,
            "cargo" => matches!(second, Some("build" | "test" | "check" | "clippy" | "fmt")),
            "go" => matches!(second, Some("build" | "test" | "vet")),
            "git" => matches!(second, Some("status" | "diff" | "log" | "show")),
            "npm" => second == Some("test") || second == Some("run") && third.is_some(),
            _ => false,
        }
}

/// Папку, открывающую пол-диска или ключи, «Всегда» не добавляет.
fn safe_directory(dir: &str) -> bool {
    let parts: Vec<&str> = dir.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
    let home = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default();
    let same = |a: &str, b: &str| a.replace('\\', "/").trim_end_matches('/').eq_ignore_ascii_case(&b.replace('\\', "/"));
    parts.len() >= 3 && !parts.contains(&"..") && !same(dir, &home) && !danger::protected_path(&format!("{dir}/"))
}

/// Разрешающие правила из подсказок Claude Code. Смену режима разрешений и
/// правила, под которые пролезет опасная команда, сюда не берём.
pub fn safe_suggestions(raw: &Value) -> Vec<Value> {
    let Some(list) = raw["permission_suggestions"].as_array() else { return Vec::new() };
    let filled = |v: &Value, ok: &dyn Fn(&Value) -> bool| v.as_array().is_some_and(|a| !a.is_empty() && a.iter().all(ok));
    list.iter()
        .filter(|s| match s["type"].as_str() {
            Some("addDirectories") => filled(&s["directories"], &|d| d.as_str().is_some_and(safe_directory)),
            Some("addRules") => {
                s["behavior"] == "allow"
                    && filled(&s["rules"], &|r| {
                        !matches!(r["toolName"].as_str(), Some("Bash" | "PowerShell" | "Monitor"))
                            || r["ruleContent"].as_str().is_some_and(safe_rule)
                    })
            }
            _ => false,
        })
        .cloned()
        .collect()
}

/// Что напечатать Claude Code. `None` — промолчать, Claude спросит как обычно.
pub fn permission_output(raw: &Value, reply: &Reply) -> Option<String> {
    let tool = raw["tool_name"].as_str().unwrap_or("");
    let mut decision = Map::new();
    match reply.decision.as_str() {
        "allow" | "always" => {
            decision.insert("behavior".into(), json!("allow"));
            if tool == "AskUserQuestion" {
                let answers = reply.answers.as_ref().filter(|a| !a.is_empty())?;
                let mut input = raw["tool_input"].as_object()?.clone();
                let questions = input.get("questions")?.as_array()?;
                let known = |k: &String| questions.iter().any(|q| q["question"] == k.as_str());
                if !answers.iter().all(|(k, v)| known(k) && v.is_string()) {
                    return None;
                }
                input.insert("answers".into(), Value::Object(answers.clone()));
                decision.insert("updatedInput".into(), Value::Object(input));
            } else if tool == "ExitPlanMode" {
                decision.insert("updatedInput".into(), raw["tool_input"].clone());
            }
            if reply.decision == "always" && !danger::is_dangerous(tool, &raw["tool_input"]) {
                let updates = safe_suggestions(raw);
                if !updates.is_empty() {
                    decision.insert("updatedPermissions".into(), Value::Array(updates));
                }
            }
        }
        "deny" => {
            decision.insert("behavior".into(), json!("deny"));
            let why = reply.message.as_deref().map(str::trim).filter(|m| !m.is_empty());
            decision.insert("message".into(), json!(why.unwrap_or("The user denied this in Maestro.")));
        }
        _ => return None,
    }
    Some(json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": decision}}).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn always_never_opens_a_hole() {
        let rule = |c: &str| {
            let raw = json!({"permission_suggestions": [{"type": "addRules", "behavior": "allow",
                "rules": [{"toolName": "Bash", "ruleContent": c}]}]});
            !safe_suggestions(&raw).is_empty()
        };
        for ok in ["npm run build", "cargo test:*", "git status *", "ls:*", "npm run lint:*"] {
            assert!(rule(ok), "{ok}");
        }
        for bad in ["curl:*", "git:*", "**", "*", ":*", "npm run:*", "node:*", "git push:*", "cargo:*"] {
            assert!(!rule(bad), "{bad}");
        }
        let dir = |d: &str| {
            !safe_suggestions(&json!({"permission_suggestions": [{"type": "addDirectories", "directories": [d]}]})).is_empty()
        };
        assert!(dir("/home/a/project") && dir("C:\\work\\a\\b"));
        assert!(!dir("C:\\") && !dir("/") && !dir("/home/a/.ssh") && !dir("/a/b/../.."));
    }
}
