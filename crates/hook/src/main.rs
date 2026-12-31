//! maestro-hook: вызывается Claude Code, передаёт событие в Maestro.
//! Правило одно: что бы ни случилось — код выхода 0, а без ясного ответа — тишина.
//!
//! `maestro-hook hook [--pipe имя]`        событие из хука
//! `maestro-hook guard <номер процесса>`   сторож: Maestro закрылся — вернуть показатель громкости Windows
//! `maestro-hook statusline [--pipe имя]`  строка состояния: только лимиты

use maestro_hook::{build_request, is_stop, now_ms, pipe, procs, read_frame, write_frame, Reply};
use maestro_hook::{permission_output, stop_output, MAX_INPUT, MODE_ENV, WAIT_SECS};
use serde_json::Value;
use std::io::{Read, Write};
use std::sync::mpsc;
use std::time::Duration;

fn main() {
    std::panic::set_hook(Box::new(|_| std::process::exit(0)));
    run();
    std::process::exit(0);
}

fn run() {
    let at = now_ms();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "guard") {
        #[cfg(windows)]
        if let Some(pid) = args.get(1).and_then(|p| p.parse().ok()) {
            maestro_hook::guard::wait_and_release(pid);
        }
        return;
    }
    let kind = if args.first().is_some_and(|a| a == "statusline") { "statusline" } else { "event" };
    let name = args
        .iter()
        .position(|a| a == "--pipe")
        .and_then(|i| args.get(i + 1).cloned())
        .or_else(|| std::env::var("MAESTRO_PIPE").ok())
        .unwrap_or_else(pipe::default_name);

    // Сначала дочитываем вход, чтобы Claude не получил обрыв записи.
    let mut input = Vec::new();
    let stdin = std::io::stdin();
    if stdin.lock().take(MAX_INPUT as u64 + 1).read_to_end(&mut input).is_err() || input.len() > MAX_INPUT {
        return;
    }
    if std::env::var_os(MODE_ENV).is_some() {
        return;
    }
    // Maestro закрыт — выходим сразу.
    let Ok(mut conn) = pipe::connect(&name) else { return };
    let text = input.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&input);
    let Ok(raw) = serde_json::from_slice::<Value>(text) else { return };
    if !raw.is_object() {
        return;
    }
    let procs = if kind == "event" { procs::ancestors() } else { Vec::new() };
    let request = build_request(kind, &raw, at, procs);
    let wait = request.wait;
    let stop = kind == "event" && is_stop(&raw);

    // Весь обмен в отдельном потоке: зависший Maestro не держит Claude.
    // `None` — просьба записана, `Some` — пришёл ответ.
    let (tx, rx) = mpsc::channel::<Option<Reply>>();
    std::thread::spawn(move || {
        if write_frame(&mut conn, &request).is_err() || tx.send(None).is_err() {
            return;
        }
        while let Ok(reply) = read_frame::<Reply>(&mut conn) {
            let last = reply.decision != "ok" || !request.wait;
            if tx.send(Some(reply)).is_err() || last {
                break;
            }
        }
    });
    // Отправку дожидаемся всегда (на занятом ПК поток стартует не сразу),
    // подтверждение — коротко: событие уже в канале и не пропадёт.
    let Ok(None) = rx.recv_timeout(Duration::from_millis(1000)) else { return };
    let ack = if wait || stop { Duration::from_millis(1500) } else { Duration::from_millis(100) };
    let Ok(Some(first)) = rx.recv_timeout(ack) else { return };
    if !wait {
        if let Some(out) = stop_output(&first).filter(|_| stop) {
            print(&out);
        }
        return;
    }
    let reply = if first.decision == "ok" {
        match rx.recv_timeout(Duration::from_secs(WAIT_SECS)) {
            Ok(Some(r)) => r,
            _ => return,
        }
    } else {
        first
    };
    if let Some(out) = permission_output(&raw, &reply) {
        print(&out);
    }
}

fn print(out: &str) {
    let mut stdout = std::io::stdout();
    let _ = stdout.write_all(out.as_bytes());
    let _ = stdout.flush();
}
