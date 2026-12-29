//! Режимы с поддельным claude: ход, отчёт, карточки, стоп, время, хвосты.
#![cfg(windows)]

use agents::{Config, Hub};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

struct Bench {
    hub: Hub,
    events: Receiver<Value>,
    dir: PathBuf,
}

/// `script` — тело .cmd после чтения задания.
fn bench(name: &str, script: &str, stream: &str) -> Bench {
    let dir = std::env::temp_dir().join(format!("maestro-mode-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    for d in ["modes", "work", "data"] {
        fs::create_dir_all(dir.join(d)).unwrap();
    }
    let fake = dir.join("claude.cmd");
    fs::write(&fake, format!("@echo off\r\necho %* > \"%~dp0args.txt\"\r\nmore > \"%~dp0prompt.txt\"\r\n{script}\r\n")).unwrap();
    fs::write(dir.join("stream.jsonl"), stream).unwrap();
    let mode = format!(
        "---\nname: Проба\nicon: eye\ncolor: #64d2ff\nfolder: {}\naccess: read\nmodel: haiku\nminutes: 1\n---\nПосмотри на проект.\n",
        dir.join("work").display()
    );
    fs::write(dir.join("modes").join("Проба.md"), mode).unwrap();
    let (tx, events) = channel();
    let hub = Hub::start(
        Config {
            language: "ru".into(),
            data_dir: dir.join("data"),
            modes_dir: dir.join("modes"),
            board_dir: dir.join("board"),
            claude_bin: Some(fake),
            pipe: Some(format!("maestro-mode-{}-{name}", std::process::id())),
            ..Config::default()
        },
        move |e| {
            let _ = tx.send(e);
        },
    );
    Bench { hub, events, dir }
}

impl Bench {
    fn run_until(&self, check: impl Fn(&Value) -> bool) -> Value {
        let end = Instant::now() + Duration::from_secs(90);
        while let Some(left) = end.checked_duration_since(Instant::now()) {
            if let Ok(e) = self.events.recv_timeout(left) {
                if e["type"] == "modes" && check(&e["run"]) {
                    return e["run"].clone();
                }
            }
        }
        panic!("не дождались режима");
    }
}

/// Ключи запуска; `echo` пишет их не в UTF-8.
fn args(b: &Bench) -> String {
    String::from_utf8_lossy(&fs::read(b.dir.join("args.txt")).unwrap()).into_owned()
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.hub.stop();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn pings(marker: &str) -> usize {
    let query = format!(
        "@(Get-CimInstance Win32_Process -Filter \"Name='PING.EXE'\" | Where-Object CommandLine -like '*{marker}*').Count"
    );
    let out = Command::new("powershell").args(["-NoProfile", "-Command", &query]).output().unwrap();
    String::from_utf8_lossy(&out.stdout).trim().parse().unwrap()
}

fn stream(result: &str) -> String {
    [
        json!({"type": "system", "subtype": "init"}),
        json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "name": "Read", "input": {"file_path": "заметка.md"}}]}}),
        json!({"type": "result", "subtype": "success", "is_error": false, "result": result}),
    ]
    .map(|v| v.to_string())
    .join("\n")
        + "\n"
}

#[test]
fn report_cards_and_no() {
    let answer = "Всё хорошо.\n\n```maestro-cards\n[{\"title\":\"Убрать лишние перерисовки\",\"why\":\"греет\",\"plan\":\"таймер\"},{\"title\":\"Добавить тесты\",\"why\":\"спокойнее\",\"plan\":\"cargo test\"}]\n```";
    let b = bench("report", "type \"%~dp0stream.jsonl\"", &stream(answer));
    assert_eq!(b.hub.command("mode.run", json!({"id": "Проба"}))["ok"], true);
    b.run_until(|r| r["step"] == "Читает заметка.md");
    let run = b.run_until(|r| r["state"] == "done");
    assert_eq!(run["cards"].as_array().unwrap().len(), 2);
    let report = PathBuf::from(run["report"].as_str().unwrap());
    assert_eq!(report.parent().unwrap().file_name().unwrap(), "Отчёты");
    assert!(report.file_name().unwrap().to_str().unwrap().ends_with(" Проба.md"));
    let text = fs::read_to_string(&report).unwrap();
    assert!(text.contains("Всё хорошо.") && text.contains("Добавить тесты") && !text.contains("maestro-cards"));
    let args = args(&b);
    for must in ["--permission-mode plan", "--permission-prompts none", "Read,Glob,Grep", "stream-json", "--strict-mcp-config", "--setting-sources user"] {
        assert!(args.contains(must), "{must}: {args}");
    }
    assert!(!args.contains("Edit") && !args.contains("Write"), "{args}");
    // Чат настоящий: у него есть номер и имя, и он остаётся в Claude Code.
    let session = run["session"].as_str().unwrap();
    assert!(args.contains(&format!("--session-id {session}")) && args.contains("--name"), "{args}");
    assert!(!args.contains("--no-session-persistence"), "{args}");
    let prompt = fs::read_to_string(b.dir.join("prompt.txt")).unwrap();
    assert!(!prompt.is_empty());

    let set = |card: &str, state: &str| b.hub.command("card.set", json!({"run": run["id"], "card": card, "state": state}));
    assert_eq!(set("2", "later")["ok"], true);
    assert_eq!(set("1", "no")["ok"], true);
    assert_eq!(set("9", "no")["ok"], false);
    assert_eq!(set("1", "что-то")["ok"], false);
    // То же предложение больше не приходит, и модель об этом предупреждена.
    assert_eq!(b.hub.command("mode.run", json!({"id": "Проба"}))["ok"], true);
    let first = run["id"].clone();
    let run = b.run_until(|r| r["state"] == "done" && r["id"] != first);
    let titles: Vec<&str> = run["cards"].as_array().unwrap().iter().map(|c| c["title"].as_str().unwrap()).collect();
    assert_eq!(titles, ["Добавить тесты"]);
    assert!(run["report"].as_str().unwrap().ends_with("Проба 2.md"));
}

/// Режим с правками: файл, который «изменил» claude, и ответ инструмента о нём.
fn edited(b: &Bench) -> (PathBuf, PathBuf, String) {
    let (old, new) = (b.dir.join("work").join("заметка.md"), b.dir.join("work").join("новая.md"));
    fs::write(&old, "раз\nДВА\n").unwrap();
    fs::write(&new, "привет\n").unwrap();
    let lines = [
        json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Правлю **заметку**."}]}}),
        json!({"type": "user", "tool_use_result": {"filePath": old, "originalFile": "раз\nдва\n",
            "structuredPatch": [{"lines": [" раз", "-два", "+ДВА"]}]}}),
        json!({"type": "user", "tool_use_result": {"type": "create", "filePath": new, "content": "привет\n", "originalFile": null, "structuredPatch": []}}),
        json!({"type": "user", "tool_use_result": "Error: Permission denied"}),
        json!({"type": "result", "subtype": "success", "is_error": false, "result":
            "Сделал.\n\n```maestro-verdict\n{\"title\":\"Заметка стала точнее\",\"done\":[\"исправил слово\"],\"check\":\"перечитал\",\"left\":\"\"}\n```\n```maestro-cards\n[{\"title\":\"Проверить соседние\",\"why\":\"b\",\"plan\":\"c\"}]\n```"}),
    ];
    (old, new, lines.map(|v| v.to_string()).join("\n") + "\n")
}

#[test]
fn verdict_changes_undo_and_card_in_the_same_chat() {
    let b = bench("verdict", "type \"%~dp0stream.jsonl\"", "");
    let (old, new, text) = edited(&b);
    fs::write(b.dir.join("stream.jsonl"), text).unwrap();
    b.hub.command("mode.run", json!({"id": "Проба"}));
    b.run_until(|r| r["steps"].as_array().is_some_and(|s| s.iter().any(|x| x["text"] == "Правлю заметку.")));
    let run = b.run_until(|r| r["state"] == "done");
    assert_eq!(run["verdict"]["title"], "Заметка стала точнее");
    let c = &run["changes"];
    assert_eq!((c[0]["name"].as_str(), c[0]["added"].as_u64(), c[0]["removed"].as_u64()), (Some("заметка.md"), Some(1), Some(1)), "{c}");
    assert_eq!((c[1]["name"].as_str(), c[1]["created"].as_bool(), c.as_array().unwrap().len()), (Some("новая.md"), Some(true), 2), "{c}");
    let report = fs::read_to_string(run["report"].as_str().unwrap()).unwrap();
    assert!(report.contains("**Итог:** Заметка стала точнее") && report.contains("заметка.md") && !report.contains("maestro-verdict"), "{report}");
    assert_eq!(run["seen"], false);
    b.hub.command("run.seen", json!({}));
    assert_eq!(b.run_until(|r| r["seen"] == true)["id"], run["id"]);

    // «Вернуть» возвращает правку и убирает созданный файл, второй раз возвращать нечего.
    let r = b.hub.command("run.undo", json!({"run": run["id"]}));
    assert_eq!((r["ok"].as_bool(), r["back"].as_u64()), (Some(true), Some(2)), "{r}");
    assert_eq!(fs::read_to_string(&old).unwrap(), "раз\nдва\n");
    assert!(!new.exists());
    assert_eq!(b.hub.command("run.undo", json!({"run": run["id"]}))["ok"], false);

    // «Сделать» продолжает тот же чат и получает право править.
    let r = b.hub.command("card.set", json!({"run": run["id"], "card": "1", "state": "doing"}));
    assert_eq!(r["ok"], true, "{r}");
    let next = b.run_until(|r| r["state"] == "done" && r["id"] != run["id"]);
    assert_eq!(next["task"], "Проверить соседние");
    let args = args(&b);
    let from = run["session"].as_str().unwrap();
    assert!(args.contains(&format!("--resume {from} --fork-session")) && args.contains("acceptEdits"), "{args}");
    assert_ne!(next["session"], run["session"]);
    // То, что только что сделано, снова не предлагается.
    assert_eq!(next["cards"].as_array().unwrap().len(), 0, "{next}");
}

#[test]
fn lost_chat_starts_afresh_and_failed_card_returns() {
    // Продолжение прежнего чата не удаётся: его уже нет.
    let script = "echo %* | findstr /c:\"--resume\" > nul && (echo No conversation found 1>&2& exit /b 1)\r\ntype \"%~dp0stream.jsonl\"";
    let answer = "Ок.\n\n```maestro-cards\n[{\"title\":\"Первое дело\",\"why\":\"b\",\"plan\":\"c\"},{\"title\":\"Второе совсем другое\",\"why\":\"b\",\"plan\":\"c\"}]\n```";
    let b = bench("lost", script, &stream(answer));
    b.hub.command("mode.run", json!({"id": "Проба"}));
    let run = b.run_until(|r| r["state"] == "done");
    b.hub.command("card.set", json!({"run": run["id"], "card": "1", "state": "doing"}));
    let next = b.run_until(|r| r["state"] == "done" && r["id"] != run["id"]);
    let titles: Vec<&str> = next["cards"].as_array().unwrap().iter().map(|c| c["title"].as_str().unwrap()).collect();
    assert_eq!(titles, ["Второе совсем другое"]);

    // Ничего не вышло — предложение возвращается в список.
    fs::write(b.dir.join("claude.cmd"), "@echo off\r\nmore > nul\r\necho boom 1>&2\r\nexit /b 3\r\n").unwrap();
    b.hub.command("card.set", json!({"run": next["id"], "card": "1", "state": "doing"}));
    let failed = b.run_until(|r| r["state"] == "failed");
    assert_eq!((failed["cards"][0]["title"].as_str(), failed["cards"][0]["state"].as_str()), (Some("Второе совсем другое"), Some("new")), "{failed}");
}

#[test]
fn mode_without_a_folder_asks_which_project() {
    let b = bench("pick", "cd > \"%~dp0where.txt\"\r\ntype \"%~dp0stream.jsonl\"", &stream("Ок."));
    let project = b.dir.join("проект");
    fs::create_dir_all(&project).unwrap();
    fs::write(b.dir.join("modes").join("Любая.md"), "---\nname: Любая\nfolder: выбрать при запуске\naccess: read\nminutes: 1\n---\nПосмотри.\n").unwrap();
    let known = |b: &Bench| {
        b.hub.command("ready", json!({}));
        let e = b.events.iter().find(|e| e["type"] == "modes").unwrap();
        e["list"].as_array().unwrap().iter().map(|m| (m["id"].as_str().unwrap().to_string(), m["pick"] == true)).collect::<Vec<_>>()
    };
    let end = Instant::now() + Duration::from_secs(20);
    while !known(&b).contains(&("Любая".into(), true)) {
        assert!(Instant::now() < end, "режим не появился");
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(known(&b).contains(&("Проба".into(), false)));
    assert_eq!(b.hub.command("mode.folders", json!({}))["ok"], true);
    assert_eq!(b.hub.command("mode.run", json!({"id": "Любая", "folder": project}))["ok"], true);
    b.run_until(|r| r["state"] == "done");
    assert!(fs::metadata(b.dir.join("where.txt")).unwrap().len() > 5);
    // Без папки честно говорит, чего не хватает.
    b.hub.command("mode.run", json!({"id": "Любая"}));
    assert!(b.run_until(|r| r["state"] == "failed")["error"].as_str().unwrap().contains("папки"));
}

#[test]
fn stop_kills_the_whole_tree() {
    let b = bench("stop", "ping -n 120 127.0.0.93 > nul", "");
    b.hub.command("mode.run", json!({"id": "Проба"}));
    let end = Instant::now() + Duration::from_secs(20);
    while pings("127.0.0.93") == 0 {
        assert!(Instant::now() < end, "потомок не запустился");
    }
    assert_eq!(b.hub.command("mode.run", json!({"id": "Проба"}))["ok"], false, "только один режим");
    assert_eq!(b.hub.command("mode.stop", json!({}))["ok"], true);
    b.run_until(|r| r["state"] == "stopped");
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(pings("127.0.0.93"), 0, "остался процесс");
}

#[test]
fn closing_maestro_kills_the_run() {
    let b = bench("close", "ping -n 120 127.0.0.94 > nul", "");
    b.hub.command("mode.run", json!({"id": "Проба"}));
    let end = Instant::now() + Duration::from_secs(20);
    while pings("127.0.0.94") == 0 {
        assert!(Instant::now() < end, "потомок не запустился");
    }
    b.hub.stop();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(pings("127.0.0.94"), 0);
}

#[test]
fn time_limit_and_failure() {
    let b = bench("limit", "ping -n 120 127.0.0.95 > nul", "");
    let started = Instant::now();
    b.hub.command("mode.run", json!({"id": "Проба"}));
    let run = b.run_until(|r| r["state"] == "failed");
    assert!(started.elapsed() >= Duration::from_secs(59));
    assert!(run["error"].as_str().unwrap().starts_with("Не уложился"), "{run}");
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(pings("127.0.0.95"), 0);

    let b = bench("crash", "echo boom 1>&2\r\nexit /b 3", "");
    b.hub.command("mode.run", json!({"id": "Проба"}));
    let run = b.run_until(|r| r["state"] == "failed");
    assert!(run["error"].as_str().unwrap().contains("boom"), "{run}");
}
