//! 15 разных файлов настроек: подключить → отключить → файл побайтно прежний.

use agents::claude::{connect, disconnect, events, is_connected, plan, refresh, Target};
use agents::text::Lang;
use serde_json::Value;
use std::fs;
use std::path::PathBuf;

fn setup(name: &str, content: Option<&[u8]>) -> (Target, PathBuf) {
    let dir = std::env::temp_dir().join(format!("maestro-set-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("claude")).unwrap();
    let hook = dir.join("Программа с пробелом").join("maestro-hook.exe");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, b"x").unwrap();
    let settings = dir.join("claude").join("settings.json");
    if let Some(c) = content {
        fs::write(&settings, c).unwrap();
    }
    (Target { settings, hook, data: dir.join("data"), pipe: None }, dir)
}

/// Текст без BOM и комментариев — как разбирает его программа.
fn value(bytes: &[u8]) -> Value {
    let text = String::from_utf8(bytes.to_vec()).unwrap();
    let mut out = String::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        // В образцах комментарии `//` стоят только после запятой или скобки, не в строках с URL.
        let cut = line.find(" //").unwrap_or(line.len());
        let line = if line.trim_start().starts_with("//") { "" } else { &line[..cut] };
        out.push_str(line);
        out.push('\n');
    }
    while let Some(a) = out.find("/*") {
        let b = out[a..].find("*/").unwrap() + a + 2;
        out.replace_range(a..b, "");
    }
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"))
}

const FOREIGN: &str = r#"{
  "model": "opus",
  "permissions": { "allow": ["Bash(ls:*)"] },
  "hooks": {
    "PreToolUse": [
      { "matcher": "Bash", "hooks": [ { "type": "command", "command": "node guard.js" } ] }
    ],
    "Stop": [
      { "hooks": [ { "type": "command", "command": "say done" } ] }
    ]
  },
  "env": { "A": "1" }
}
"#;

fn cases() -> Vec<(&'static str, Option<Vec<u8>>)> {
    let b = |s: &str| Some(s.as_bytes().to_vec());
    vec![
        ("no-file", None),
        ("empty", b("")),
        ("spaces", b("  \n\n")),
        ("empty-object", b("{}")),
        ("empty-object-lines", b("{\n}\n")),
        ("foreign", b(FOREIGN)),
        ("foreign-crlf", Some(FOREIGN.replace('\n', "\r\n").into_bytes())),
        ("foreign-tabs", Some(FOREIGN.replace("  ", "\t").into_bytes())),
        ("minified", b(r#"{"model":"opus","hooks":{"Stop":[{"hooks":[{"type":"command","command":"x"}]}]}}"#)),
        ("comments", b("// мои настройки\n{\n  \"model\": \"opus\", // модель\n  /* блок */\n  \"hooks\": {\n    // чужое\n    \"Stop\": [] // пусто\n  }\n}\n")),
        ("bom", b("\u{feff}{\n  \"model\": \"opus\"\n}\n")),
        ("cyrillic", b("{\n  \"env\": { \"ПРИВЕТ\": \"Ёжик \\u0041 «»\" },\n  \"outputStyle\": \"Кратко\"\n}")),
        ("no-newline-at-end", b("{\n    \"cleanupPeriodDays\": 30\n}")),
        ("own-status-line", b("{\n  \"statusLine\": { \"type\": \"command\", \"command\": \"my.sh\" }\n}\n")),
        ("empty-hooks", b("{\n  \"hooks\": {}\n}\n")),
        ("empty-events", b("{\n  \"hooks\": {\n    \"Stop\": [],\n    \"PreToolUse\": [\n    ]\n  }\n}\n")),
    ]
}

#[test]
fn connect_then_disconnect_restores_bytes() {
    let cases = cases();
    assert!(cases.len() >= 14);
    for (name, content) in cases {
        let (t, dir) = setup(name, content.as_deref());
        let preview = plan(&t, Lang::Ru).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(preview.preview.contains("maestro-hook"), "{name}: {}", preview.preview);
        assert_eq!(fs::read(&t.settings).ok(), content, "{name}: просмотр ничего не пишет");

        let (done, backup) = connect(&t, Lang::Ru).unwrap_or_else(|e| panic!("{name}: {e}"));
        let after = fs::read(&t.settings).unwrap();
        if let Some(c) = &content {
            assert_eq!(&fs::read(backup.expect(name)).unwrap(), c, "{name}: копия");
        }
        let v = value(&after);
        for e in events() {
            let mine = v["hooks"][e].as_array().unwrap_or_else(|| panic!("{name}: нет {e}")).iter()
                .filter(|g| g.to_string().contains("maestro-hook"))
                .count();
            assert_eq!(mine, 1, "{name}: {e}");
        }
        assert!(is_connected(&t), "{name}");
        // Чужое на месте и в прежнем порядке.
        if let Some(old) = content.as_deref().filter(|c| !String::from_utf8_lossy(c).trim().is_empty()) {
            let old = value(old);
            for (k, x) in old.as_object().unwrap() {
                if k != "hooks" {
                    assert_eq!(&v[k], x, "{name}: {k}");
                }
            }
            if let Some(hooks) = old["hooks"].as_object() {
                for (e, list) in hooks {
                    for (i, g) in list.as_array().unwrap().iter().enumerate() {
                        assert_eq!(&v["hooks"][e][i], g, "{name}: чужой хук {e}");
                    }
                }
            }
        }
        assert_eq!(done.status_line, name != "own-status-line", "{name}");

        // Повторное подключение ничего не удваивает.
        let (again, _) = connect(&t, Lang::Ru).unwrap();
        assert!(again.connected && again.preview.is_empty(), "{name}: {}", again.preview);
        assert_eq!(fs::read(&t.settings).unwrap(), after, "{name}: второе подключение");

        disconnect(&t, Lang::Ru).unwrap();
        assert_eq!(fs::read(&t.settings).ok(), content, "{name}: после отключения");
        let _ = fs::remove_dir_all(dir);
    }
}

#[test]
fn broken_files_are_left_alone() {
    let bad: [(&str, &[u8]); 6] = [
        ("cut", b"{\n  \"model\": \"opus\",\n  \"hooks\": {"),
        ("array", b"[1,2]"),
        ("comma", b"{\"a\":1,}"),
        ("utf16", b"\xff\xfe{\0}\0"),
        ("hooks-list", b"{\"hooks\": []}"),
        ("event-object", b"{\"hooks\": {\"Stop\": {}}}"),
    ];
    for (name, content) in bad {
        let (t, dir) = setup(name, Some(content));
        let error = connect(&t, Lang::Ru).err().unwrap_or_else(|| panic!("{name}: принят"));
        assert!(error.starts_with("Файл настроек Claude Code не тронут:"), "{name}: {error}");
        assert_eq!(fs::read(&t.settings).unwrap(), content, "{name}");
        assert_eq!(fs::read_dir(dir.join("claude")).unwrap().count(), 1, "{name}: лишние файлы");
        let _ = fs::remove_dir_all(dir);
    }
}

/// После подключения человек правил файл сам: убираем только своё.
#[test]
fn edited_after_connect_keeps_the_edits() {
    let (t, dir) = setup("edited", Some(FOREIGN.as_bytes()));
    connect(&t, Lang::Ru).unwrap();
    let text = fs::read_to_string(&t.settings).unwrap().replace("\"opus\"", "\"sonnet\"");
    fs::write(&t.settings, &text).unwrap();
    disconnect(&t, Lang::Ru).unwrap();
    let now = fs::read_to_string(&t.settings).unwrap();
    assert!(!now.contains("maestro-hook"), "{now}");
    assert_eq!(value(now.as_bytes()), value(FOREIGN.replace("\"opus\"", "\"sonnet\"").as_bytes()));
    assert_eq!(now, FOREIGN.replace("\"opus\"", "\"sonnet\""), "и отступы прежние");

    // Переподключение поверх правок, потом отключение возвращает уже правленый файл.
    connect(&t, Lang::Ru).unwrap();
    disconnect(&t, Lang::Ru).unwrap();
    assert_eq!(fs::read_to_string(&t.settings).unwrap(), now);
    let _ = fs::remove_dir_all(dir);
}

/// Пустые разделы, комментарии и похожие чужие команды остаются.
#[test]
fn what_looks_like_ours_stays() {
    let src = "{\n  \"model\": \"opus\",\n  \"hooks\": {\n    // чужое\n    \"Stop\": [],\n    \"$comment\": \"см. ] выше\",\n    \"Notification\": [\n      { \"hooks\": [ { \"type\": \"command\", \"command\": \"node maestro-hook-logger.js\" } ] }\n    ]\n  },\n  \"statusLine\": { \"type\": \"command\", \"command\": \"my.sh | maestro-hook statusline\" }\n}\n";
    let (t, dir) = setup("looks", Some(src.as_bytes()));
    assert!(!is_connected(&t));
    connect(&t, Lang::Ru).unwrap();
    let edited = fs::read_to_string(&t.settings).unwrap().replace("\"opus\"", "\"sonnet\"");
    fs::write(&t.settings, edited).unwrap();
    connect(&t, Lang::Ru).unwrap();
    disconnect(&t, Lang::Ru).unwrap();
    assert_eq!(fs::read_to_string(&t.settings).unwrap(), src.replace("\"opus\"", "\"sonnet\""));
    // То же, но правка после переподключения: убираем только своё.
    connect(&t, Lang::Ru).unwrap();
    let edited = fs::read_to_string(&t.settings).unwrap().replace("\"sonnet\"", "\"haiku\"");
    fs::write(&t.settings, edited).unwrap();
    disconnect(&t, Lang::Ru).unwrap();
    assert_eq!(fs::read_to_string(&t.settings).unwrap(), src.replace("\"opus\"", "\"haiku\""));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn new_version_renews_only_its_own_lines() {
    let (mut t, dir) = setup("refresh", Some(FOREIGN.as_bytes()));
    assert!(!refresh(&t, Lang::Ru).unwrap(), "не подключено — не лезем");
    connect(&t, Lang::Ru).unwrap();
    assert!(!refresh(&t, Lang::Ru).unwrap());
    // Прошлая версия ставила иное время ожидания.
    let old = fs::read_to_string(&t.settings).unwrap().replace("\"timeout\": 5", "\"timeout\": 9");
    fs::write(&t.settings, &old).unwrap();
    let hook = std::mem::replace(&mut t.hook, dir.join("claude").join("other.exe"));
    fs::write(&t.hook, b"x").unwrap();
    assert!(!refresh(&t, Lang::Ru).unwrap(), "записи другой копии");
    t.hook = hook;
    assert!(refresh(&t, Lang::Ru).unwrap());
    assert!(!fs::read_to_string(&t.settings).unwrap().contains("\"timeout\": 9"));
    disconnect(&t, Lang::Ru).unwrap();
    assert_eq!(value(&fs::read(&t.settings).unwrap()), value(FOREIGN.as_bytes()));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn missing_helper_changes_nothing() {
    let (mut t, dir) = setup("nohelper", Some(b"{}"));
    t.hook = dir.join("нет.exe");
    assert!(connect(&t, Lang::Ru).is_err());
    assert_eq!(fs::read(&t.settings).unwrap(), b"{}");
    let _ = fs::remove_dir_all(dir);
}
