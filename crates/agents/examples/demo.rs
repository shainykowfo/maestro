//! Весь путь одного сеанса: просьба → работа → разрешение → вопрос → ответ → готово.
//! Хук настоящий, события записанные. Запуск:
//! `cargo build` и `cargo run -p agents --example demo`.

use agents::{Config, Hub};
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

fn main() {
    let exe = std::env::current_exe().expect("путь программы");
    let hook = exe
        .ancestors()
        .nth(2)
        .expect("папка target")
        .join(format!("maestro-hook{}", std::env::consts::EXE_SUFFIX));
    if !hook.is_file() {
        eprintln!("нет {}: сначала cargo build", hook.display());
        std::process::exit(1);
    }
    let dir = std::env::temp_dir().join(format!("maestro-demo-{}", std::process::id()));
    let pipe = format!("maestro-demo-{}", std::process::id());
    let (tx, rx) = mpsc::channel::<Value>();
    let hub = Hub::start(
        Config {
            language: "ru".into(),
            data_dir: dir.join("data"),
            modes_dir: dir.join("modes"),
            board_dir: dir.join("board"),
            claude_dir: Some(dir.join("claude")),
            hook_path: Some(hook.clone()),
            pipe: Some(pipe.clone()),
            ..Config::default()
        },
        move |event| {
            println!("← {event}");
            let _ = tx.send(event);
        },
    );

    let send = |mut event: Value| -> Child {
        event["session_id"] = json!("demo");
        event["cwd"] = json!("C:\\Projects\\Voxly");
        println!("→ {}", event["hook_event_name"].as_str().unwrap_or(""));
        let mut child = Command::new(&hook)
            .args(["hook", "--pipe", &pipe])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("запуск хука");
        child
            .stdin
            .take()
            .expect("stdin")
            .write_all(event.to_string().as_bytes())
            .expect("запись");
        child
    };
    let step = |event: Value| {
        send(event).wait().expect("хук");
        std::thread::sleep(Duration::from_millis(100));
    };
    // Дождаться просьбы в событиях и вернуть её номер.
    let asked = || loop {
        let event = rx.recv_timeout(Duration::from_secs(5)).expect("событие ask");
        if event["type"] == "ask" {
            if let Some(id) = event["list"][0]["id"].as_str() {
                break id.to_string();
            }
        }
    };
    let answered = |child: Child| {
        let out = child.wait_with_output().expect("хук");
        println!("  хук напечатал для Claude: {}", String::from_utf8_lossy(&out.stdout));
    };

    step(json!({"hook_event_name": "SessionStart", "source": "startup"}));
    step(json!({"hook_event_name": "UserPromptSubmit", "prompt": "Ускорить распознавание"}));
    step(json!({"hook_event_name": "PreToolUse", "tool_name": "Edit", "tool_input": {"file_path": "src/flow.rs"}}));

    let child = send(json!({"hook_event_name": "PermissionRequest", "tool_name": "Bash",
        "tool_input": {"command": "npm run build", "description": "Собрать проект"}}));
    let id = asked();
    println!("   команда ask.answer: {}", hub.command("ask.answer", json!({"id": id, "decision": "allow"})));
    answered(child);

    let child = send(json!({"hook_event_name": "PermissionRequest", "tool_name": "AskUserQuestion",
        "tool_input": {"questions": [{"question": "Какой движок?", "header": "Движок", "multiSelect": false,
            "options": [{"label": "Локальный", "description": "на ПК"}, {"label": "Облачный", "description": "через сеть"}]}]}}));
    let id = asked();
    println!("   команда ask.reply: {}", hub.command("ask.reply", json!({"id": id, "answers": {"Какой движок?": "Локальный"}})));
    answered(child);

    step(json!({"hook_event_name": "Stop", "last_assistant_message": "Готово: стало быстрее."}));
    step(json!({"hook_event_name": "SessionEnd", "reason": "other"}));
    hub.stop();
    let _ = std::fs::remove_dir_all(dir);
}
