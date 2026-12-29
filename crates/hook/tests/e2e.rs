//! Настоящий maestro-hook против настоящего Hub: записанные события Claude Code.

use agents::{Config, Hub};
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

const HOOK: &str = env!("CARGO_BIN_EXE_maestro-hook");

fn unique(name: &str) -> String {
    static N: AtomicUsize = AtomicUsize::new(0);
    format!("maestro-test-{}-{name}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst))
}

struct Bench {
    hub: Hub,
    events: Receiver<Value>,
    pipe: String,
    dir: PathBuf,
    /// Просьбы, которые уже видели.
    seen: std::cell::RefCell<std::collections::HashSet<String>>,
}

fn config(dir: &std::path::Path, pipe: &str) -> Config {
    Config {
        language: "ru".into(),
        data_dir: dir.join("data"),
        modes_dir: dir.join("modes"),
        board_dir: dir.join("board"),
        claude_dir: Some(dir.join("claude")),
        hook_path: Some(HOOK.into()),
        pipe: Some(pipe.into()),
        ..Config::default()
    }
}

fn bench(name: &str) -> Bench {
    let pipe = unique(name);
    let dir = std::env::temp_dir().join(&pipe);
    std::fs::create_dir_all(dir.join("modes")).unwrap();
    std::fs::create_dir_all(dir.join("board")).unwrap();
    start(dir, pipe)
}

fn start(dir: PathBuf, pipe: String) -> Bench {
    let (tx, events) = channel();
    let hub = Hub::start(config(&dir, &pipe), move |e| {
        let _ = tx.send(e);
    });
    Bench { hub, events, pipe, dir, seen: Default::default() }
}

fn spawn(pipe: &str, mode: &str, input: &[u8], env: &[(&str, &str)]) -> Child {
    let mut child = Command::new(HOOK)
        .args([mode, "--pipe", pipe])
        .envs(env.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child
}

/// Выход всегда 0; возвращает то, что увидел бы Claude.
fn finish(child: Child) -> String {
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(out.stderr.is_empty(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

fn event(name: &str, session: &str, extra: Value) -> Value {
    let mut e = json!({"hook_event_name": name, "session_id": session, "cwd": format!("C:\\p\\{session}"),
        "transcript_path": "C:\\t.jsonl", "permission_mode": "default"});
    for (k, v) in extra.as_object().unwrap() {
        e[k] = v.clone();
    }
    e
}

impl Bench {
    fn send(&self, name: &str, session: &str, extra: Value) -> String {
        finish(spawn(&self.pipe, "hook", event(name, session, extra).to_string().as_bytes(), &[]))
    }

    /// Ждёт снимок нужного вида, удовлетворяющий условию.
    fn until(&self, kind: &str, check: impl Fn(&Value) -> bool) -> Value {
        let end = Instant::now() + Duration::from_secs(8);
        let mut seen = Value::Null;
        while let Some(left) = end.checked_duration_since(Instant::now()) {
            if let Ok(e) = self.events.recv_timeout(left) {
                if e["type"] == kind {
                    if check(&e) {
                        return e;
                    }
                    seen = e;
                }
            }
        }
        panic!("не дождались {kind}; последнее: {seen}");
    }

    fn agent(&self, session: &str, check: impl Fn(&Value) -> bool) -> Value {
        let pick = |e: &Value| e["list"].as_array().unwrap().iter().find(|a| a["id"] == session).cloned();
        let snapshot = self.until("agents", |e| pick(e).is_some_and(|a| check(&a)));
        pick(&snapshot).unwrap()
    }

    /// Запускает ждущий хук и возвращает его вместе с просьбой.
    fn ask(&self, session: &str, extra: Value) -> (Child, Value) {
        let input = event("PermissionRequest", session, extra).to_string();
        let child = spawn(&self.pipe, "hook", input.as_bytes(), &[]);
        let fresh = |a: &Value| {
            a["session"] == session && !self.seen.borrow().contains(a["id"].as_str().unwrap())
        };
        let list = self.until("ask", |e| e["list"].as_array().unwrap().iter().any(fresh));
        let ask = list["list"].as_array().unwrap().iter().find(|a| fresh(a)).unwrap().clone();
        self.seen.borrow_mut().insert(ask["id"].as_str().unwrap().to_string());
        (child, ask)
    }

    fn answer(&self, ask: &Value, decision: &str) -> Value {
        self.hub.command("ask.answer", json!({"id": ask["id"], "decision": decision}))
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.hub.stop();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn bash(command: &str) -> Value {
    json!({"tool_name": "Bash", "tool_input": {"command": command, "description": "зачем"}})
}

fn decision(out: &str) -> Value {
    let v: Value = serde_json::from_str(out).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert_eq!(v["hookSpecificOutput"]["hookEventName"], "PermissionRequest");
    v["hookSpecificOutput"]["decision"].clone()
}

#[test]
fn every_event_of_one_session() {
    let b = bench("events");
    assert_eq!(b.send("SessionStart", "Voxly", json!({"source": "startup", "model": "claude-haiku"})), "");
    let a = b.agent("Voxly", |a| a["state"] == "idle");
    assert_eq!((a["project"].as_str(), a["model"].as_str()), (Some("Voxly"), Some("claude-haiku")));
    assert!(a.get("title").is_none());

    b.send("UserPromptSubmit", "Voxly", json!({"prompt": "Ускорить распознавание\nи паузы"}));
    let a = b.agent("Voxly", |a| a["state"] == "working");
    assert_eq!(a["title"], "Ускорить распознавание и паузы");

    b.send("PreToolUse", "Voxly", json!({"tool_name": "Edit", "tool_input": {"file_path": "src/flow.rs"}}));
    let a = b.agent("Voxly", |a| a["action"] == "Правит flow.rs");
    assert_eq!(a["steps"][0]["text"], "Правит flow.rs");

    b.send("PostToolUse", "Voxly", json!({"tool_name": "Edit", "tool_input": {"file_path": "src/flow.rs"}, "tool_response": {}}));
    b.send("PostToolUseFailure", "Voxly", json!({"tool_name": "Bash", "tool_input": {"command": "x"}, "error": "Exit code 1"}));
    b.agent("Voxly", |a| a["state"] == "working");

    b.send("Notification", "Voxly", json!({"notification_type": "permission_prompt", "message": "m"}));
    b.agent("Voxly", |a| a["state"] == "waiting");

    b.send("SubagentStart", "Voxly", json!({"agent_id": "s1", "agent_type": "Explore"}));
    b.send("SubagentStart", "Voxly", json!({"agent_id": "s2", "agent_type": "Plan"}));
    b.agent("Voxly", |a| a["subagents"] == 2);
    b.send("PreToolUse", "Voxly", json!({"agent_id": "s1", "tool_name": "Grep", "tool_input": {}}));
    b.send("SubagentStop", "Voxly", json!({"agent_id": "s1", "agent_type": "Explore"}));
    b.send("SubagentStop", "Voxly", json!({"agent_id": "internal", "agent_type": ""}));
    b.agent("Voxly", |a| a["subagents"] == 1);

    b.send("Stop", "Voxly", json!({"last_assistant_message": "Я".repeat(900), "background_tasks": [{"type": "subagent"}]}));
    b.agent("Voxly", |a| a["state"] == "working" && a["action"] == "Ждёт помощников");
    b.send("Stop", "Voxly", json!({"last_assistant_message": "Я".repeat(900), "background_tasks": [{"type": "shell"}]}));
    let a = b.agent("Voxly", |a| a["state"] == "done");
    assert_eq!(a["lastMessage"].as_str().unwrap().chars().count(), 400);
    assert_eq!(a["subagents"], 0);

    b.send("UserPromptSubmit", "Voxly", json!({"prompt": "ещё"}));
    b.send("StopFailure", "Voxly", json!({"error": "rate_limit"}));
    b.agent("Voxly", |a| a["state"] == "error" && a["action"] == "Кончился лимит" && a["title"] != "ещё");
    b.send("UserPromptSubmit", "Voxly", json!({"prompt": "ещё"}));
    b.send("Interrupt", "Voxly", json!({"source": "user", "reason": "stop"}));
    b.agent("Voxly", |a| a["state"] == "idle" && a["action"] == "Остановлен");

    b.send("SessionEnd", "Voxly", json!({"reason": "other"}));
    b.until("agents", |e| e["list"].as_array().unwrap().is_empty());
}

#[test]
fn words_reach_a_working_chat() {
    let b = bench("words");
    let say = |text: &str| b.hub.command("agent.say", json!({"session": "Voxly", "text": text}));
    assert_eq!(say("привет")["ok"], false);
    b.send("UserPromptSubmit", "Voxly", json!({"prompt": "Собери установщик"}));
    b.agent("Voxly", |a| a["state"] == "working");
    assert_eq!(say("и проверь его")["ok"], true);
    b.agent("Voxly", |a| a["words"] == 1);

    // Чат собрался закончить — получил слова и работает дальше.
    let out: Value = serde_json::from_str(&b.send("Stop", "Voxly", json!({"last_assistant_message": "Готово"}))).unwrap();
    assert_eq!(out["decision"], "block");
    assert!(out["reason"].as_str().unwrap().ends_with("и проверь его"));
    let a = b.agent("Voxly", |a| a.get("words").is_none());
    assert_eq!(a["state"], "working");

    // Второй раз сказать нечего — заканчивает как обычно.
    assert_eq!(b.send("Stop", "Voxly", json!({"last_assistant_message": "Проверил"})), "");
    b.agent("Voxly", |a| a["state"] == "done");
}

#[test]
fn statusline_gives_limits() {
    let b = bench("limits");
    let input = json!({"session_id": "x", "model": {"display_name": "Haiku"}, "rate_limits": {
        "five_hour": {"used_percentage": 42.34, "resets_at": 1_790_000_000u64},
        "seven_day": {"used_percentage": 17}}});
    assert_eq!(finish(spawn(&b.pipe, "statusline", input.to_string().as_bytes(), &[])), "");
    let l = b.until("limits", |_| true);
    assert_eq!(l["fiveHour"], json!({"used": 42.3, "resetsAt": 1_790_000_000_000u64}));
    assert_eq!(l["week"], json!({"used": 17.0}));
    // Без лимитов (подписка их не дала) ничего не выдумываем.
    finish(spawn(&b.pipe, "statusline", b"{\"session_id\":\"x\"}", &[]));
    b.hub.command("ready", json!({}));
    assert_eq!(b.until("limits", |_| true)["week"], json!({"used": 17.0}));
}

#[test]
fn allow_deny_always_pass() {
    let b = bench("answers");
    let suggestions = json!([
        {"type": "addRules", "behavior": "allow", "rules": [{"toolName": "Bash", "ruleContent": "npm run build"}], "destination": "localSettings"},
        {"type": "setMode", "mode": "bypassPermissions", "destination": "session"}]);
    let mut ask_for = bash("npm run build");
    ask_for["permission_suggestions"] = suggestions.clone();

    let (child, ask) = b.ask("A", ask_for.clone());
    assert_eq!((ask["kind"].as_str(), ask["tool"].as_str()), (Some("permission"), Some("Bash")));
    assert_eq!((ask["text"].as_str(), ask["detail"].as_str()), (Some("npm run build"), Some("зачем")));
    assert_eq!((ask["danger"].as_bool(), ask["always"].as_bool()), (Some(false), Some(true)));
    assert!(ask["expiresAt"].as_u64().unwrap() > 0);
    b.agent("A", |a| a["state"] == "waiting");
    assert_eq!(b.answer(&ask, "allow")["ok"], true);
    assert_eq!(decision(&finish(child)), json!({"behavior": "allow"}));
    b.agent("A", |a| a["state"] == "working" && a["action"] != "Ждёт разрешения");
    // Старый ответ на новую просьбу не действует.
    let (child, next) = b.ask("A", ask_for.clone());
    assert_ne!(next["id"], ask["id"]);
    assert_eq!(b.answer(&ask, "allow")["ok"], false);
    assert_eq!(b.answer(&next, "always")["ok"], true);
    let d = decision(&finish(child));
    assert_eq!(d["updatedPermissions"], json!([suggestions[0]]));

    let (child, ask) = b.ask("A", ask_for.clone());
    let r = b.hub.command("ask.answer", json!({"id": ask["id"], "decision": "deny", "message": "не сейчас"}));
    assert_eq!(r["ok"], true);
    assert_eq!(decision(&finish(child)), json!({"behavior": "deny", "message": "не сейчас"}));

    let (child, ask) = b.ask("A", ask_for);
    assert_eq!(b.hub.command("ask.pass", json!({"id": ask["id"]}))["ok"], true);
    assert_eq!(finish(child), "");

    let mut bad = bash("git push --force");
    bad["permission_suggestions"] = suggestions;
    let (child, ask) = b.ask("A", bad);
    assert_eq!((ask["danger"].as_bool(), ask["always"].as_bool()), (Some(true), Some(false)));
    assert_eq!(b.answer(&ask, "always")["ok"], false);
    assert_eq!(b.answer(&ask, "что угодно")["ok"], false);
    assert_eq!(b.answer(&ask, "allow")["ok"], true);
    assert_eq!(decision(&finish(child)), json!({"behavior": "allow"}));
}

#[test]
fn question_and_plan() {
    let b = bench("question");
    let input = json!({"questions": [
        {"question": "Какой движок?", "header": "Движок", "multiSelect": false, "options": [{"label": "A", "description": "a"}]},
        {"question": "Что ещё?", "header": "Ещё", "multiSelect": true, "options": [{"label": "B"}, {"label": "C"}]}]});
    let (child, ask) = b.ask("Q", json!({"tool_name": "AskUserQuestion", "tool_input": input}));
    assert_eq!(ask["kind"], "question");
    assert_eq!(ask["questions"], input["questions"]);
    b.agent("Q", |a| a["action"] == "Задал вопрос");
    assert_eq!(b.answer(&ask, "allow")["ok"], false);
    let reply = |answers: Value| b.hub.command("ask.reply", json!({"id": ask["id"], "answers": answers}));
    assert_eq!(reply(json!({"Какой движок?": "A"}))["ok"], false);
    assert_eq!(reply(json!({"Какой движок?": "A", "Что ещё?": "B, C", "лишнее": "x"}))["ok"], false);
    assert_eq!(reply(json!({"Какой движок?": "A", "Что ещё?": "B, C"}))["ok"], true);
    let d = decision(&finish(child));
    assert_eq!(d["behavior"], "allow");
    assert_eq!(d["updatedInput"]["questions"], input["questions"]);
    assert_eq!(d["updatedInput"]["answers"], json!({"Какой движок?": "A", "Что ещё?": "B, C"}));

    let plan = json!({"plan": "1. сделать"});
    let (child, ask) = b.ask("Q", json!({"tool_name": "ExitPlanMode", "tool_input": plan}));
    b.answer(&ask, "allow");
    assert_eq!(decision(&finish(child))["updatedInput"], plan);
}

#[test]
fn answered_elsewhere_or_hook_killed() {
    let b = bench("elsewhere");
    // Ответили в окне Claude: инструмент отработал.
    let (child, _) = b.ask("A", bash("ls"));
    b.send("PostToolUse", "A", bash("ls"));
    b.until("ask", |e| e["list"].as_array().unwrap().is_empty());
    assert_eq!(finish(child), "");
    // Чужой инструмент просьбу не закрывает; конец хода — закрывает.
    let (child, ask) = b.ask("A", bash("ls"));
    b.send("PostToolUse", "A", bash("pwd"));
    b.send("Stop", "A", json!({}));
    assert_eq!(finish(child), "");
    assert_eq!(b.answer(&ask, "allow")["ok"], false);
    // Claude сам прервал хук.
    let (mut child, ask) = b.ask("A", bash("ls"));
    child.kill().unwrap();
    child.wait().unwrap();
    b.until("ask", |e| e["list"].as_array().unwrap().is_empty());
    assert_eq!(b.answer(&ask, "allow")["ok"], false);
}

#[test]
fn helper_keeps_waiting_and_session_end_clears() {
    let b = bench("helpers");
    b.send("UserPromptSubmit", "H", json!({"prompt": "p"}));
    b.send("SubagentStart", "H", json!({"agent_id": "h1"}));
    let mut ask_for = bash("ls");
    ask_for["agent_id"] = json!("h1");
    let (child, ask) = b.ask("H", ask_for);
    // Основной агент закончил ход, помощник всё ещё спрашивает.
    b.send("Stop", "H", json!({"background_tasks": [{"type": "subagent"}]}));
    assert!(b.hub.states().contains(&("H".to_string(), "waiting")));
    assert_eq!(b.answer(&ask, "allow")["ok"], true);
    assert_eq!(decision(&finish(child))["behavior"], "allow");
    b.send("SessionEnd", "H", json!({}));
    assert!(b.hub.states().is_empty());
}

#[test]
fn two_sessions_at_once() {
    let b = bench("two");
    let (first, a) = b.ask("One", bash("echo 1"));
    let (second, c) = b.ask("Two", bash("echo 2"));
    let both = b.hub.states();
    assert_eq!(both.len(), 2);
    assert!(both.iter().all(|s| s.1 == "waiting"), "{both:?}");
    b.answer(&c, "deny");
    assert_eq!(decision(&finish(second))["behavior"], "deny");
    b.agent("One", |x| x["state"] == "waiting");
    b.answer(&a, "allow");
    assert_eq!(decision(&finish(first))["behavior"], "allow");
    // Две просьбы одного сеанса: сеанс ждёт, пока есть хоть одна.
    let (x, ax) = b.ask("One", bash("echo x"));
    let (y, ay) = b.ask("One", bash("echo y"));
    b.answer(&ax, "allow");
    finish(x);
    assert!(b.hub.states().contains(&("One".to_string(), "waiting")));
    b.answer(&ay, "allow");
    finish(y);
    assert!(b.hub.states().contains(&("One".to_string(), "working")));
}

#[test]
fn many_parallel_hooks() {
    let b = bench("parallel");
    let children: Vec<Child> = (0..24)
        .map(|i| {
            let e = event("UserPromptSubmit", &format!("s{i}"), json!({"prompt": "p"}));
            spawn(&b.pipe, "hook", e.to_string().as_bytes(), &[])
        })
        .collect();
    for c in children {
        assert_eq!(finish(c), "");
    }
    let end = Instant::now() + Duration::from_secs(5);
    while b.hub.states().len() < 24 && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(b.hub.states().len(), 24, "{:?}", b.hub.states());
}

#[test]
fn restart_keeps_sessions_but_no_text() {
    let b = bench("restart");
    b.send("UserPromptSubmit", "R", json!({"prompt": "СЕКРЕТНАЯ просьба"}));
    b.send("Stop", "R", json!({"last_assistant_message": "СЕКРЕТНЫЙ ответ"}));
    let (child, _) = b.ask("W", bash("echo СЕКРЕТНАЯ команда"));
    b.hub.stop();
    // Ждущий хук отпущен молча: Claude спросит сам.
    assert_eq!(finish(child), "");
    for f in std::fs::read_dir(b.dir.join("data")).unwrap() {
        let text = std::fs::read_to_string(f.unwrap().path()).unwrap();
        assert!(!text.contains("СЕКРЕТ"), "{text}");
    }
    let again = start(b.dir.clone(), unique("restart2"));
    let states = again.hub.states();
    assert!(states.contains(&("R".to_string(), "done")), "{states:?}");
    // Claude всё ещё ждёт в своём окне: сеанс так и ждёт.
    assert!(states.contains(&("W".to_string(), "waiting")), "{states:?}");
    // Сеанс, начавшийся без нас, появляется с первого же события.
    again.send("PreToolUse", "New", json!({"tool_name": "Read", "tool_input": {"file_path": "a.txt"}}));
    again.agent("New", |a| a["state"] == "working" && a["action"] == "Читает a.txt");
}

#[test]
fn garbage_and_five_megabytes() {
    let b = bench("garbage");
    let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    let cases: [&[u8]; 9] = [
        b"",
        b"not json",
        b"[1,2,3]",
        b"{\"hook_event_name\":\"PermissionRequest\"}",
        b"{\"hook_event_name\":5,\"session_id\":[1]}",
        b"\xff\xfe\x00garbage",
        b"{\"session_id\":\"x\",\"hook_event_name\":\"Unknown\"",
        b"null",
        deep.as_bytes(),
    ];
    for input in cases {
        assert_eq!(finish(spawn(&b.pipe, "hook", input, &[])), "");
    }
    let big = "ы".repeat(2_600_000); // больше 5 МБ
    let e = event("PreToolUse", "big", json!({"tool_name": "Write", "tool_input": {"file_path": "a.txt", "content": big}}));
    assert!(e.to_string().len() > 5_000_000);
    let started = Instant::now();
    b.send("PreToolUse", "big", json!({"tool_name": "Write", "tool_input": {"file_path": "a.txt", "content": big}}));
    assert!(started.elapsed() < Duration::from_secs(3));
    b.agent("big", |a| a["action"] == "Пишет a.txt");
    // Огромный вход в ждущей просьбе: ответ всё равно приходит.
    let (child, ask) = b.ask("big", json!({"tool_name": "Write", "tool_input": {"file_path": "b.txt", "content": big}}));
    b.answer(&ask, "allow");
    assert_eq!(decision(&finish(child)), json!({"behavior": "allow"}));
    // Неизвестная команда — ответ словами, а не паника.
    assert_eq!(b.hub.command("nope", json!(null))["ok"], false);
    assert_eq!(b.hub.command("ask.answer", json!("мусор"))["ok"], false);
}

#[test]
fn own_runs_are_invisible() {
    let b = bench("own");
    let input = event("PermissionRequest", "mode", bash("echo")).to_string();
    let started = Instant::now();
    let child = spawn(&b.pipe, "hook", input.as_bytes(), &[("MAESTRO_MODE", "1")]);
    assert_eq!(finish(child), "");
    assert!(started.elapsed() < Duration::from_secs(2));
    assert!(b.hub.states().is_empty());
}

#[test]
fn maestro_closed_or_hung() {
    let pipe = unique("closed");
    let input = event("PermissionRequest", "x", bash("ls")).to_string();
    let started = Instant::now();
    assert_eq!(finish(spawn(&pipe, "hook", input.as_bytes(), &[])), "");
    assert!(started.elapsed() < Duration::from_secs(2));

    // Канал есть, но никто не отвечает.
    let listener = std::sync::Arc::new(maestro_hook::pipe::Listener::bind(&pipe).unwrap());
    let server = std::sync::Arc::clone(&listener);
    let hung = std::thread::spawn(move || {
        let mut held = Vec::new();
        while let Ok(Some(c)) = server.accept() {
            held.push(c);
        }
    });
    for name in ["Stop", "PermissionRequest"] {
        let started = Instant::now();
        let input = event(name, "x", bash("ls")).to_string();
        assert_eq!(finish(spawn(&pipe, "hook", input.as_bytes(), &[])), "");
        assert!(started.elapsed() < Duration::from_secs(4), "{name}: {:?}", started.elapsed());
    }
    listener.close();
    hung.join().unwrap();

    // Ответ битый.
    let pipe = unique("broken");
    let listener = maestro_hook::pipe::Listener::bind(&pipe).unwrap();
    let server = std::thread::spawn(move || {
        let mut c = listener.accept().unwrap().unwrap();
        let _: maestro_hook::Request = maestro_hook::read_frame(&mut c).unwrap();
        c.write_all(b"\xff\xff\xff\xffjunk").unwrap();
        c.finish();
    });
    assert_eq!(finish(spawn(&pipe, "hook", input.as_bytes(), &[])), "");
    server.join().unwrap();
}

#[test]
fn second_maestro_does_not_steal_the_channel() {
    let b = bench("twice");
    let (tx, events) = channel();
    let other = Hub::start(config(&b.dir.join("other"), &b.pipe), move |e| {
        let _ = tx.send(e);
    });
    let error = std::iter::from_fn(|| events.recv_timeout(Duration::from_secs(2)).ok()).find(|e| e["type"] == "error");
    assert!(error.unwrap()["text"].as_str().unwrap().contains("канал занят"));
    other.stop();
    b.send("SessionStart", "still", json!({}));
    b.agent("still", |a| a["state"] == "idle");
}

#[test]
fn board_and_modes_folders_are_watched() {
    let b = bench("watch");
    b.until("modes", |e| e["list"].as_array().unwrap().is_empty());
    std::thread::sleep(Duration::from_millis(300));
    let mode = "---\nname: Ревизия\naccess: read\nfolder: C:\\\n---\nПосмотри.\n";
    std::fs::write(b.dir.join("modes").join("Ревизия.md"), mode).unwrap();
    b.until("modes", |e| e["list"][0]["id"] == "Ревизия");
    let spec = b.dir.join("board").join("2026-12-28 ТЗ — Проба.md");
    std::fs::write(&spec, "x").unwrap();
    let board = b.until("board", |e| e["list"][0]["state"] == "ready");
    assert_eq!(board["list"][0]["line"], format!("Прочитай целиком и выполни {}", spec.display()));
    std::fs::write(b.dir.join("board").join("2026-12-28 DeepSeek — Проба.md"), "Статус: на приёмке\n").unwrap();
    let board = b.until("board", |e| e.get("done").is_some());
    assert_eq!((board["list"][0]["state"].as_str(), board["done"]["title"].as_str()), (Some("review"), Some("Проба")));
}

/// Замер: `mx.sh test --release -- --ignored --nocapture`.
#[test]
#[ignore = "замер времени: запускать отдельно и в release"]
fn latency_200_runs() {
    let input = event("PreToolUse", "t", bash("ls")).to_string();
    let measure = |pipe: &str| {
        let mut times: Vec<f64> = (0..200)
            .map(|_| {
                let started = Instant::now();
                assert_eq!(finish(spawn(pipe, "hook", input.as_bytes(), &[])), "");
                started.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        times.sort_by(f64::total_cmp);
        (times[100], times[199])
    };
    let closed = measure(&unique("none"));
    let b = bench("latency");
    let open = measure(&b.pipe);
    println!("Maestro закрыт: медиана {:.1} мс, худший {:.1} мс", closed.0, closed.1);
    println!("Maestro открыт: медиана {:.1} мс, худший {:.1} мс", open.0, open.1);
    for (median, worst) in [closed, open] {
        assert!(median <= 30.0 && worst <= 150.0);
    }
}
