//! Слова для человека: что делает сеанс и о чём просит.

use maestro_hook::clip_middle;
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Ru,
    En,
}

impl Lang {
    pub fn parse(s: &str) -> Lang {
        if s.eq_ignore_ascii_case("en") {
            Lang::En
        } else {
            Lang::Ru
        }
    }

    pub fn t(self, ru: &'static str, en: &'static str) -> &'static str {
        match self {
            Lang::Ru => ru,
            Lang::En => en,
        }
    }
}

/// Одна строка без переводов и управляющих знаков, не длиннее `max`.
pub fn one_line(s: &str, max: usize) -> String {
    let clean: String = s
        .chars()
        .take(max * 4)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let joined = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    cut(&joined, max)
}

pub fn cut(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Имя файла или папки без пути (и для чужих разделителей).
pub fn file_name(path: &str) -> String {
    let p = path.trim_end_matches(['/', '\\']);
    p.rsplit(['/', '\\']).next().unwrap_or(p).to_string()
}

fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |x| x.1);
    let rest = rest.split(['/', '?', '#']).next().unwrap_or("");
    rest.rsplit('@').next().unwrap_or(rest)
}

fn shell(cmd: &str, lang: Lang) -> String {
    let c = cmd.to_lowercase();
    let has = |list: &[&str]| list.iter().any(|x| c.contains(x));
    let text = if has(&["cargo test", "npm test", "npm run test", "pytest", "go test", "jest", "vitest", "mx.sh test"]) {
        lang.t("Запускает тесты", "Running tests")
    } else if has(&["cargo build", "npm run build", "go build", "msbuild", "tauri build", "cargo check", "mx.sh app"]) {
        lang.t("Собирает проект", "Building the project")
    } else if has(&["npm install", "npm i ", "pip install", "cargo add", "pnpm install", "yarn add", "winget install"]) {
        lang.t("Устанавливает пакеты", "Installing packages")
    } else if has(&["git commit"]) {
        lang.t("Делает коммит", "Committing")
    } else if has(&["git push"]) {
        lang.t("Отправляет изменения", "Pushing changes")
    } else if c.trim_start().starts_with("git ") {
        lang.t("Смотрит историю git", "Using git")
    } else {
        lang.t("Выполняет команду", "Running a command")
    };
    text.to_string()
}

/// «Правит flow.rs», «Запускает тесты».
pub fn action(tool: &str, input: &Value, lang: Lang) -> String {
    let s = |k: &str| input[k].as_str().unwrap_or("");
    let with = |ru: &'static str, en: &'static str, what: String| {
        if what.is_empty() {
            lang.t(ru, en).to_string()
        } else {
            format!("{} {}", lang.t(ru, en), one_line(&what, 48))
        }
    };
    match tool {
        "Read" => with("Читает", "Reading", file_name(s("file_path"))),
        "Edit" | "MultiEdit" => with("Правит", "Editing", file_name(s("file_path"))),
        "Write" => with("Пишет", "Writing", file_name(s("file_path"))),
        "NotebookEdit" => with("Правит", "Editing", file_name(s("notebook_path"))),
        "Glob" => lang.t("Ищет файлы", "Looking for files").into(),
        "Grep" => lang.t("Ищет в коде", "Searching the code").into(),
        "Bash" | "PowerShell" | "Monitor" => shell(s("command"), lang),
        "WebSearch" => lang.t("Ищет в интернете", "Searching the web").into(),
        "WebFetch" => with("Читает", "Reading", host(s("url")).to_string()),
        "Agent" | "Task" => lang.t("Запускает помощника", "Starting a helper").into(),
        "TodoWrite" | "TaskCreate" | "TaskUpdate" => lang.t("Ведёт план", "Updating the plan").into(),
        "AskUserQuestion" => lang.t("Задаёт вопрос", "Asking a question").into(),
        "ExitPlanMode" => lang.t("Показывает план", "Showing the plan").into(),
        "Skill" => with("Открывает навык", "Opening skill", s("skill").to_string()),
        t if t.starts_with("mcp__") => {
            let mut parts = t.split("__").skip(1);
            let server = parts.next().unwrap_or("");
            let name = parts.next().unwrap_or("");
            // Подключения claude.ai называются длинными номерами — тогда по действию.
            let what = if server.len() > 30 || server.matches('-').count() >= 4 { name } else { server };
            with("Использует", "Using", what.replace('_', " "))
        }
        "" => lang.t("Работает", "Working").into(),
        other => with("Работает:", "Working:", other.to_string()),
    }
}

/// Что показать в просьбе: само действие и зачем.
pub fn ask_text(tool: &str, input: &Value, lang: Lang) -> (String, String) {
    let s = |k: &str| input[k].as_str().unwrap_or("");
    let detail = one_line(s("description"), 200);
    let text = match tool {
        "Bash" | "PowerShell" | "Monitor" => clip_middle(s("command"), maestro_hook::MAX_SHOWN),
        "Read" | "Edit" | "MultiEdit" | "Write" => clip_middle(s("file_path"), 300),
        "NotebookEdit" => clip_middle(s("notebook_path"), 300),
        "WebFetch" => clip_middle(s("url"), 300),
        "WebSearch" => clip_middle(s("query"), 300),
        "ExitPlanMode" => clip_middle(s("plan"), 1500),
        _ => {
            let body = if input.is_null() { String::new() } else { input.to_string() };
            clip_middle(&format!("{tool} {body}"), 600)
        }
    };
    let why = if detail.is_empty() { action(tool, input, lang) } else { detail };
    (text, why)
}

/// Название чата, как в самом Claude Code: последняя строка `custom-title` или `ai-title` в хвосте журнала.
pub fn chat_title(log: &str) -> Option<String> {
    let mut auto = None;
    for l in log.lines().rev().filter(|l| l.contains("-title\"")) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(l) else { continue };
        match v["type"].as_str() {
            Some("custom-title") => return v["customTitle"].as_str().map(|t| one_line(t, 80)).filter(|t| !t.is_empty()),
            Some("ai-title") if auto.is_none() => auto = v["aiTitle"].as_str().map(|t| one_line(t, 80)).filter(|t| !t.is_empty()),
            _ => {}
        }
    }
    auto
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_title_prefers_the_name_given_by_the_user() {
        let log = "{\"type\":\"custom-title\",\"customTitle\":\"Old\"}\n{\"type\":\"ai-title\",\"aiTitle\":\"Auto\"}\n{\"type\":\"user\",\"text\":\"a \\\"custom-title\\\" word\"}\n";
        assert_eq!(chat_title(log).as_deref(), Some("Old"));
        assert_eq!(chat_title("{\"type\":\"ai-title\",\"aiTitle\":\"Auto\"}").as_deref(), Some("Auto"));
        assert_eq!(chat_title("tail of a cut line}\n{}"), None);
    }
    use serde_json::json;

    #[test]
    fn phrases() {
        let ru = Lang::Ru;
        assert_eq!(action("Edit", &json!({"file_path": "C:\\a\\flow.rs"}), ru), "Правит flow.rs");
        assert_eq!(action("Bash", &json!({"command": "cargo test -q"}), ru), "Запускает тесты");
        assert_eq!(action("mcp__github__create_issue", &json!({}), ru), "Использует github");
        assert_eq!(action("WebFetch", &json!({"url": "https://u@docs.rs/x"}), ru), "Читает docs.rs");
        assert_eq!(one_line("a\n\t b", 10), "a b");
        assert_eq!(cut("абвгд", 4), "абв…");
    }
}
