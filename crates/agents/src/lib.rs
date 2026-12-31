//! Агенты Claude Code, режимы и доска заданий для Maestro. Без Tauri.
//!
//! `Hub::start(config, on_event)` поднимает канал для `maestro-hook` и следит за
//! папками; `Hub::command(name, args)` — команды из `docs/CONTRACT.md`;
//! события (`agents`, `ask`, `limits`, `modes`, `board`, `error`) приходят в
//! `on_event` готовыми снимками.

mod board;
pub mod claude;
pub mod desktop;
mod jsonc;
pub mod modes;
mod sessions;
pub mod text;

use maestro_hook::{now_ms, pipe, read_frame, write_frame, Reply, Request};
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use serde_json::{json, Map, Value};
use sessions::{Changes, Session, Sessions, State};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};
use text::{cut, Lang};

#[derive(Debug, Clone, Default)]
pub struct Config {
    pub modes_dir: PathBuf,
    pub board_dir: PathBuf,
    /// "ru" или "en".
    pub language: String,
    /// Папка данных Maestro.
    pub data_dir: PathBuf,
    /// Папка настроек Claude Code; по умолчанию `CLAUDE_CONFIG_DIR` или `~/.claude`.
    pub claude_dir: Option<PathBuf>,
    /// maestro-hook; по умолчанию рядом с программой.
    pub hook_path: Option<PathBuf>,
    /// Claude Code; по умолчанию ищем в PATH.
    pub claude_bin: Option<PathBuf>,
    /// Открывать чат режима в приложении Claude, когда тот закончил.
    pub open_chat: bool,
    /// Не раскрывать остров с просьбой, если окно этого чата уже на переднем плане.
    pub hide_in_front: bool,
    /// Имя канала; по умолчанию своё для пользователя.
    pub pipe: Option<String>,
}

const ACCEPTORS: usize = 4;

struct Data {
    sessions: Sessions,
    limits: Option<Value>,
    modes: Vec<modes::Mode>,
    memory: modes::Memory,
    stop_run: Option<Arc<AtomicBool>>,
    tasks: Vec<board::Task>,
    sent: BTreeSet<String>,
}

enum Out {
    Event(Value),
    Quit,
}

struct Inner {
    cfg: Config,
    /// Язык и папки можно сменить на ходу.
    english: AtomicBool,
    open_chat: AtomicBool,
    hide_in_front: AtomicBool,
    dirs: Mutex<[PathBuf; 2]>,
    data: Mutex<Data>,
    out: Sender<Out>,
    listener: Option<pipe::Listener>,
    stopping: AtomicBool,
    connections: AtomicUsize,
}

pub struct Hub {
    inner: Arc<Inner>,
    threads: Mutex<Vec<JoinHandle<()>>>,
    /// Закрытие этого канала будит следящий поток, и тот выходит.
    wake: Mutex<Option<Sender<()>>>,
}

fn ok() -> Value {
    json!({"ok": true})
}

fn no(text: impl Into<String>) -> Value {
    json!({"ok": false, "error": text.into()})
}

/// Берёт название чата из хвоста его журнала, не чаще раза в 20 секунд.
fn read_title(s: &mut Session, now: u64) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    if s.transcript.is_empty() || now < s.title_at + 20_000 {
        return false;
    }
    s.title_at = now;
    let mut tail = Vec::new();
    let read = fs::File::open(&s.transcript).and_then(|mut f| {
        let len = f.metadata()?.len();
        f.seek(SeekFrom::Start(len.saturating_sub(256 * 1024)))?;
        f.take(256 * 1024).read_to_end(&mut tail)
    });
    match read.ok().and_then(|_| text::chat_title(&String::from_utf8_lossy(&tail))) {
        Some(t) if t != s.title => {
            s.title = t;
            true
        }
        _ => false,
    }
}

impl Inner {
    fn lang(&self) -> Lang {
        Lang::parse(if self.english.load(Ordering::SeqCst) { "en" } else { "ru" })
    }

    /// Папка режимов и папка заданий.
    fn dirs(&self) -> [PathBuf; 2] {
        self.dirs.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn lock(&self) -> MutexGuard<'_, Data> {
        self.data.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Вызывается под замком: порядок снимков совпадает с порядком изменений.
    fn emit(&self, event: Value) {
        let _ = self.out.send(Out::Event(event));
    }

    fn can_focus(&self, data: &Data) -> impl Fn(&Session) -> bool {
        let procs: Vec<_> = data.sessions.map.values().flat_map(|s| s.procs.iter().cloned()).collect();
        let windows = desktop::windows(&procs);
        move |s| desktop::pick(&s.procs, &s.project, &windows).is_some()
    }

    fn emit_changes(&self, data: &Data, ch: &Changes) {
        if ch.asks {
            self.emit(data.sessions.asks_json());
        }
        if ch.agents || ch.asks {
            self.emit(data.sessions.agents_json(self.can_focus(data)));
            self.save("sessions.json", &data.sessions.to_disk());
        }
    }

    fn save(&self, name: &str, value: &Value) {
        let path = self.cfg.data_dir.join(name);
        if let Err(e) = claude::write_atomic(&path, value.to_string().as_bytes()) {
            let what = self.lang().t("Не удалось сохранить данные Maestro:", "Could not save Maestro data:");
            self.emit(json!({"type": "error", "text": format!("{what} {e}")}));
        }
    }

    fn load<T: serde::de::DeserializeOwned + Default>(cfg: &Config, name: &str) -> T {
        fs::read(cfg.data_dir.join(name))
            .ok()
            .filter(|b| b.len() < 4 * 1024 * 1024)
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    fn save_memory(&self, data: &Data) {
        if let Ok(v) = serde_json::to_value(&data.memory) {
            self.save("modes.json", &v);
        }
    }

    fn emit_modes(&self, data: &Data) {
        self.emit(modes::modes_json(&data.modes, &data.memory));
    }

    fn emit_all(&self) {
        let data = self.lock();
        self.emit(data.sessions.agents_json(self.can_focus(&data)));
        self.emit(data.sessions.asks_json());
        if let Some(l) = &data.limits {
            self.emit(l.clone());
        }
        self.emit_modes(&data);
        self.emit(board::board_json(&data.tasks, None));
    }

    /// Перечитывает папки режимов и заданий.
    fn rescan(&self) {
        let [modes_dir, board_dir] = self.dirs();
        let found = modes::load(&modes_dir);
        let mut data = self.lock();
        let before = modes::modes_json(&data.modes, &data.memory);
        data.modes = found;
        if before != modes::modes_json(&data.modes, &data.memory) {
            self.emit_modes(&data);
        }
        let tasks = board::scan(&board_dir, &data.sent);
        let done = board::finished(&data.tasks, &tasks);
        let changed = board::board_json(&tasks, None) != board::board_json(&data.tasks, None);
        data.tasks = tasks;
        for d in &done {
            self.emit(board::board_json(&data.tasks, Some(d)));
        }
        if changed && done.is_empty() {
            self.emit(board::board_json(&data.tasks, None));
        }
    }

    fn statusline(&self, event: &Value, now: u64) {
        let window = |name: &str| {
            let w = &event["rate_limits"][name];
            let used = w["used_percentage"].as_f64()?;
            let mut o = json!({"used": (used.clamp(0.0, 100.0) * 10.0).round() / 10.0});
            if let Some(at) = w["resets_at"].as_u64() {
                o["resetsAt"] = json!(at.saturating_mul(1000));
            }
            Some(o)
        };
        let mut limits = json!({"type": "limits", "at": now});
        let mut any = false;
        for (key, name) in [("fiveHour", "five_hour"), ("week", "seven_day")] {
            if let Some(w) = window(name) {
                limits[key] = w;
                any = true;
            }
        }
        let mut data = self.lock();
        if any {
            let same = data.limits.as_ref().is_some_and(|old| {
                old["fiveHour"] == limits["fiveHour"] && old["week"] == limits["week"]
            });
            if !same {
                self.save("limits.json", &limits);
                self.emit(limits.clone());
            }
            data.limits = Some(limits);
        }
        let model = event["model"]["display_name"].as_str().map(|m| text::one_line(m, 40));
        let id = event["session_id"].as_str().unwrap_or("");
        if let (Some(model), Some(s)) = (model, data.sessions.map.get_mut(id)) {
            if s.model != model {
                s.model = model;
                self.emit(data.sessions.agents_json(self.can_focus(&data)));
            }
        }
    }

    /// Разговор с одним хуком.
    fn serve(&self, mut conn: pipe::Conn) {
        let Ok(req) = read_frame::<Request>(&mut conn) else { return };
        let now = now_ms();
        if req.kind == "event" && maestro_hook::is_stop(&req.event) {
            // Чат заканчивает ответ. Есть слова человека — отдаём их, и он работает дальше.
            let id = req.event["session_id"].as_str().unwrap_or("");
            let mut data = self.lock();
            if let Some(text) = data.sessions.hand_over(id, self.lang(), now) {
                let sent = write_frame(&mut conn, &Reply { message: Some(text), ..Reply::of("say") }).is_ok();
                self.emit_changes(&data, &Changes { agents: true, asks: false });
                drop(data);
                if sent {
                    return conn.finish();
                }
            }
        }
        if write_frame(&mut conn, &Reply::of("ok")).is_err() && req.wait {
            return;
        }
        if req.kind == "statusline" {
            self.statusline(&req.event, now);
            return conn.finish();
        }
        let (tx, rx) = mpsc::channel();
        let ask = {
            let mut data = self.lock();
            let mut ch = data.sessions.apply(&req, self.lang(), now);
            if let Some(s) = data.sessions.map.get_mut(req.event["session_id"].as_str().unwrap_or("")) {
                ch.agents |= read_title(s, now);
            }
            let mut ask = None;
            if req.wait {
                let hide = self.hide_in_front.load(Ordering::SeqCst);
                ask = data.sessions.ask(&req, tx, self.lang(), now, |s| {
                    hide && desktop::in_front(&s.procs, &s.project)
                });
                ch.asks |= ask.is_some();
            }
            self.emit_changes(&data, &ch);
            ask
        };
        let Some(ask) = ask else {
            if req.wait {
                let _ = write_frame(&mut conn, &Reply::of("pass"));
            }
            return conn.finish();
        };
        loop {
            match rx.recv_timeout(Duration::from_millis(150)) {
                Ok(reply) => {
                    let _ = write_frame(&mut conn, &reply);
                    return conn.finish();
                }
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {
                    if conn.alive() {
                        continue;
                    }
                    let mut data = self.lock();
                    if data.sessions.drop_ask(&ask) {
                        self.emit_changes(&data, &Changes { agents: true, asks: true });
                    }
                    return;
                }
            }
        }
    }

    fn accept_loop(self: &Arc<Self>) {
        let Some(listener) = &self.listener else { return };
        while !self.stopping.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok(Some(conn)) => {
                    // Не больше 64 разговоров сразу: лишний просто закрывается.
                    if self.connections.fetch_add(1, Ordering::SeqCst) >= 64 {
                        self.connections.fetch_sub(1, Ordering::SeqCst);
                        continue;
                    }
                    let me = Arc::clone(self);
                    let spawned = std::thread::Builder::new().spawn(move || {
                        me.serve(conn);
                        me.connections.fetch_sub(1, Ordering::SeqCst);
                    });
                    if spawned.is_err() {
                        self.connections.fetch_sub(1, Ordering::SeqCst);
                    }
                }
                Ok(None) => break,
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        }
    }

    /// Следит за папками и раз в несколько секунд — за процессами сеансов.
    fn watch(&self, stop: mpsc::Receiver<()>, wake: Sender<()>) {
        let dirty = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&dirty);
        let mut watcher: Option<RecommendedWatcher> =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                if event.is_ok_and(|e| !e.kind.is_access()) {
                    flag.store(true, Ordering::SeqCst);
                    let _ = wake.send(());
                }
            })
            .ok();
        let mut watched: [Option<PathBuf>; 2] = [None, None];
        let mut tick = SystemTime::now();
        loop {
            for (dir, on) in self.dirs().iter().zip(watched.iter_mut()) {
                // Папка могла появиться позже, пропасть или смениться в настройках.
                let now = dir.is_dir().then(|| dir.clone());
                if now == *on {
                    continue;
                }
                if let (Some(old), Some(w)) = (on.take(), watcher.as_mut()) {
                    let _ = w.unwatch(&old);
                }
                *on = now.filter(|d| watcher.as_mut().is_some_and(|w| w.watch(d, RecursiveMode::NonRecursive).is_ok()));
                dirty.store(true, Ordering::SeqCst);
            }
            if dirty.swap(false, Ordering::SeqCst) {
                // Редакторы пишут файл в несколько приёмов.
                std::thread::sleep(Duration::from_millis(250));
                dirty.store(false, Ordering::SeqCst);
                self.rescan();
            }
            if tick.elapsed().is_ok_and(|d| d >= Duration::from_secs(3)) {
                tick = SystemTime::now();
                let mut data = self.lock();
                let ch = data.sessions.tick(desktop::alive, self.lang(), now_ms());
                self.emit_changes(&data, &ch);
            }
            match stop.recv_timeout(Duration::from_secs(3)) {
                Ok(()) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if self.stopping.load(Ordering::SeqCst) {
                return;
            }
        }
    }

    fn target(&self) -> Result<claude::Target, String> {
        target_of(&self.cfg, self.lang())
    }

    fn claude_command(&self, name: &str) -> Value {
        let t = match self.target() {
            Ok(t) => t,
            Err(e) => return no(e),
        };
        let done = |plan: claude::Plan, backup: Option<PathBuf>| {
            let mut o = json!({"ok": true, "preview": plan.preview, "file": t.settings,
                "statusLine": plan.status_line, "connected": plan.connected});
            if let Some(b) = backup {
                o["backup"] = json!(b);
            }
            o
        };
        match name {
            "claude.preview" => match claude::plan(&t, self.lang()) {
                Ok(p) => done(p, None),
                Err(e) => no(e),
            },
            "claude.connect" => match claude::connect(&t, self.lang()) {
                Ok((p, backup)) => done(p, backup),
                Err(e) => no(e),
            },
            _ => match claude::disconnect(&t, self.lang()) {
                Ok(()) => ok(),
                Err(e) => no(e),
            },
        }
    }

    fn answer(&self, name: &str, args: &Value) -> Value {
        let lang = self.lang();
        let id = args["id"].as_str().unwrap_or("");
        let gone = || no(lang.t("Эта просьба уже неактуальна", "This request is no longer active"));
        let mut data = self.lock();
        let Some(ask) = data.sessions.asks.iter().find(|a| a.id == id) else { return gone() };
        let question = !ask.questions.is_empty();
        let reply = match name {
            "ask.pass" => Reply::of("pass"),
            "ask.answer" => {
                let decision = args["decision"].as_str().unwrap_or("");
                if !matches!(decision, "allow" | "deny" | "always") || (question && decision != "deny") {
                    return no(lang.t("Такой ответ здесь не подходит", "That answer does not fit here"));
                }
                if decision == "always" && !ask.always {
                    return no(lang.t("Для этой команды «Всегда» недоступно", "“Always” is not available for this one"));
                }
                let message = args["message"].as_str().map(|m| cut(m, 1000));
                Reply { message, ..Reply::of(decision) }
            }
            _ => {
                let answers: Map<String, Value> = args["answers"].as_object().cloned().unwrap_or_default();
                let all = ask.questions.iter().all(|q| {
                    q["question"].as_str().is_some_and(|t| {
                        answers.get(t).and_then(Value::as_str).is_some_and(|a| !a.trim().is_empty())
                    })
                });
                if !question || !all || answers.len() != ask.questions.len() {
                    return no(lang.t("Ответь на все вопросы", "Answer every question"));
                }
                Reply { answers: Some(answers), ..Reply::of("allow") }
            }
        };
        let Some(ask) = data.sessions.take(id) else { return gone() };
        let sent = ask.tx.send(reply).is_ok();
        let focus = (name == "ask.pass")
            .then(|| data.sessions.map.get(&ask.session).map(|s| (s.procs.clone(), s.project.clone())))
            .flatten();
        self.emit_changes(&data, &Changes { agents: true, asks: true });
        drop(data);
        if let Some((procs, project)) = focus {
            desktop::focus(&procs, &project);
        }
        if sent {
            ok()
        } else {
            gone()
        }
    }

    fn agent_command(&self, name: &str, args: &Value) -> Value {
        let lang = self.lang();
        let id = args["session"].as_str().unwrap_or("");
        let mut data = self.lock();
        let Some(s) = data.sessions.map.get_mut(id) else {
            return no(lang.t("Такого сеанса уже нет", "That session is gone"));
        };
        match name {
            "agent.say" => match data.sessions.say(id, args["text"].as_str().unwrap_or(""), lang) {
                Ok(()) => {
                    self.emit_changes(&data, &Changes { agents: true, asks: false });
                    ok()
                }
                Err(e) => no(e),
            },
            "agent.hide" => {
                s.hidden = true;
                self.emit_changes(&data, &Changes { agents: true, asks: false });
                ok()
            }
            "agent.folder" => {
                let dir = PathBuf::from(&s.cwd);
                drop(data);
                // Только папка: чужая строка не должна запускать файл.
                if dir.is_dir() && desktop::open(&dir).is_ok() {
                    ok()
                } else {
                    no(lang.t("Не удалось открыть папку", "Could not open the folder"))
                }
            }
            _ => {
                let (procs, project) = (s.procs.clone(), s.project.clone());
                drop(data);
                if desktop::focus(&procs, &project) {
                    ok()
                } else {
                    no(lang.t("Окно этого сеанса не найдено", "This session's window was not found"))
                }
            }
        }
    }

    fn run_mode(self: &Arc<Self>, id: &str, folder: Option<&str>) -> Value {
        let data = self.lock();
        let Some(mut mode) = data.modes.iter().find(|m| m.id == id).cloned() else {
            return no(self.lang().t("Нет такого режима", "No such mode"));
        };
        if let Some(folder) = folder.map(PathBuf::from).filter(|f| f.is_absolute()) {
            mode.folder = folder;
        }
        let rejected = data.memory.rejected.get(&mode.id).cloned().unwrap_or_default();
        let prompt = modes::prompt(&mode, &rejected, self.lang());
        self.start(data, mode, prompt, None, modes::Run::default())
    }

    /// Начинает работу в новом чате Claude Code; `from` — чат, знания которого нужны.
    fn start(
        self: &Arc<Self>,
        mut data: MutexGuard<'_, Data>,
        mode: modes::Mode,
        prompt: String,
        from: Option<String>,
        base: modes::Run,
    ) -> Value {
        let lang = self.lang();
        let Some(claude_bin) = modes::find_claude(self.cfg.claude_bin.as_deref()) else {
            return no(lang.t("Claude Code не найден", "Claude Code was not found"));
        };
        if data.stop_run.is_some() {
            return no(lang.t("Уже идёт другой режим", "Another mode is already running"));
        }
        let now = now_ms();
        let stop = Arc::new(AtomicBool::new(false));
        data.stop_run = Some(Arc::clone(&stop));
        let what = if base.task.is_empty() { &mode.name } else { &base.task };
        let mut chat = modes::Chat { id: modes::chat_id(), from, title: text::one_line(&format!("{what} · {}", desktop::today()), 80) };
        if base.task.is_empty() {
            data.memory.last_run.insert(mode.id.clone(), now);
        }
        data.memory.begin(modes::Run {
            id: format!("r{now}"),
            mode: mode.id.clone(),
            name: mode.name.clone(),
            session: chat.id.clone(),
            state: "running".into(),
            started_at: now,
            step: lang.t("Запускается", "Starting").into(),
            folder: mode.folder.clone(),
            ..base
        });
        self.save_memory(&data);
        self.emit_modes(&data);
        drop(data);
        let me = Arc::clone(self);
        std::thread::spawn(move || {
            let limit = Duration::from_secs(mode.minutes * 60);
            // Прежний чат мог быть уже удалён: тогда начинаем с чистого.
            for last in [chat.from.is_none(), true] {
                let mut silent = true;
                let mut lost = false;
                modes::execute(&claude_bin, &mode, &chat, prompt.clone(), Arc::clone(&stop), limit, me.lang(), |p| match p {
                    modes::Progress::Finished(out) if !last && silent && out.state == "failed" => lost = true,
                    p => {
                        silent = false;
                        me.progress(&mode, p);
                    }
                });
                if !lost {
                    break;
                }
                chat.from = None;
            }
        });
        ok()
    }

    fn undo_file(&self, run: &str) -> PathBuf {
        self.cfg.data_dir.join("undo").join(format!("{run}.json"))
    }

    fn progress(self: &Arc<Self>, mode: &modes::Mode, p: modes::Progress) {
        let now = now_ms();
        let mut data = self.lock();
        let rejected = data.memory.rejected.get(&mode.id).cloned().unwrap_or_default();
        let Some(run) = data.memory.run.as_mut() else { return };
        match p {
            modes::Progress::Step(step) => run.step(step, now),
            modes::Progress::Changed { change, before } => {
                let file = self.undo_file(&run.id);
                let known = change.created || before.is_some();
                let path = change.path.clone();
                if run.change(change) && known {
                    let mut copies: Vec<modes::Copy> =
                        fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
                    copies.push(modes::Copy { path, before, after: None });
                    if let Ok(bytes) = serde_json::to_vec(&copies) {
                        let _ = claude::write_atomic(&file, &bytes);
                    }
                }
            }
            modes::Progress::Finished(out) => {
                let (verdict, rest) = modes::extract_verdict(&out.answer);
                let (found, body) = modes::extract_cards(&rest);
                run.state = out.state.into();
                run.error = out.error;
                run.verdict = verdict;
                run.finished_at = now;
                run.step = String::new();
                // Недоделанное предложение возвращается, непросмотренные остаются.
                let mut cards = std::mem::take(&mut run.cards);
                if let Some(card) = run.doing.take().filter(|_| run.state != "done") {
                    cards.insert(0, modes::Card { state: "new".into(), ..card });
                }
                for card in modes::make_cards(found, &rejected) {
                    if !cards.iter().any(|c| modes::same(&c.title, &card.title)) && !modes::same(&run.task, &card.title) {
                        cards.push(card);
                    }
                }
                cards.truncate(5);
                for (i, c) in cards.iter_mut().enumerate() {
                    c.id = (i + 1).to_string();
                }
                run.cards = cards;
                self.seal_undo(&run.id);
                if !body.is_empty() || run.verdict.is_some() || !run.changes.is_empty() {
                    match modes::save_report(&self.dirs()[0], mode, run, &body, self.lang()) {
                        Ok(path) => run.report = path.to_string_lossy().into_owned(),
                        Err(e) => run.error = e.to_string(),
                    }
                }
                let chat = (run.state != "stopped" && self.open_chat.load(Ordering::SeqCst)).then(|| run.session.clone());
                data.stop_run = None;
                self.save_memory(&data);
                if let Some(chat) = chat {
                    let me = Arc::clone(self);
                    std::thread::spawn(move || {
                        desktop::open_chat_quietly(&chat, || {
                            let data = me.lock();
                            me.stopping.load(Ordering::SeqCst) || data.memory.run.iter().chain(&data.memory.history).any(|r| r.session == chat && r.opened)
                        });
                    });
                }
            }
        }
        self.emit_modes(&data);
    }

    /// Запоминает, какими режим оставил файлы, и убирает копии старых запусков.
    fn seal_undo(&self, run: &str) {
        let file = self.undo_file(run);
        if let Some(mut copies) = fs::read(&file).ok().and_then(|b| serde_json::from_slice::<Vec<modes::Copy>>(&b).ok()) {
            for c in &mut copies {
                c.after = modes::print(&c.path);
            }
            if let Ok(bytes) = serde_json::to_vec(&copies) {
                let _ = claude::write_atomic(&file, &bytes);
            }
        }
        let Some(list) = file.parent().and_then(|d| fs::read_dir(d).ok()) else { return };
        let mut old: Vec<PathBuf> = list.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
        old.sort();
        let extra = old.len().saturating_sub(20);
        for p in &old[..extra] {
            let _ = fs::remove_file(p);
        }
    }

    /// Команды к готовому запуску: открыть чат, отчёт или файл, вернуть правки назад.
    fn run_command(&self, name: &str, args: &Value) -> Value {
        let lang = self.lang();
        let mut data = self.lock();
        let Some(run) = data.memory.find(args["run"].as_str().unwrap_or("")) else {
            return no(lang.t("Такого запуска уже нет", "That run is gone"));
        };
        let opened = |r: std::io::Result<()>| match r {
            Ok(()) => ok(),
            Err(e) => no(format!("{} {e}", lang.t("Не удалось открыть:", "Could not open:"))),
        };
        match name {
            "run.seen" => {
                if !run.seen && run.state != "running" {
                    run.seen = true;
                    self.save_memory(&data);
                    self.emit_modes(&data);
                }
                ok()
            }
            "run.chat" => {
                if run.state == "running" {
                    return no(lang.t("Чат откроется, когда работа закончится", "The chat opens when the work is done"));
                }
                let id = run.session.clone();
                run.opened = true;
                self.save_memory(&data);
                drop(data);
                opened(desktop::open_chat(&id))
            }
            "run.file" => {
                let at = args["index"].as_u64().unwrap_or(u64::MAX) as usize;
                let Some(path) = run.changes.get(at).map(|c| c.path.clone()) else {
                    return no(lang.t("Такого файла в списке нет", "No such file in the list"));
                };
                drop(data);
                // Сценарий по двойному щелчку запустился бы, поэтому открываем только текст.
                let text = path.extension().is_some_and(|x| ["md", "txt"].iter().any(|t| x.eq_ignore_ascii_case(t)));
                opened(desktop::open_checked(if text { &path } else { path.parent().unwrap_or(&path) }))
            }
            "run.undo" => {
                if run.state == "running" || run.undone {
                    return no(lang.t("Возвращать нечего", "Nothing to undo"));
                }
                let file = self.undo_file(&run.id);
                let copies: Vec<modes::Copy> =
                    fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
                let total = run.changes.len();
                let (back, _) = modes::undo(&copies);
                if back == 0 {
                    return no(lang.t("Вернуть не вышло: файлы уже изменились", "Could not undo: the files have changed since"));
                }
                run.undone = true;
                let _ = fs::remove_file(&file);
                self.save_memory(&data);
                self.emit_modes(&data);
                json!({"ok": true, "back": back, "left": total.saturating_sub(back)})
            }
            _ => {
                let report = run.report.clone();
                drop(data);
                opened(desktop::open_checked(Path::new(&report)))
            }
        }
    }

    fn set_card(self: &Arc<Self>, args: &Value) -> Value {
        let lang = self.lang();
        let state = args["state"].as_str().unwrap_or("");
        let card_id = args["card"].as_str().unwrap_or("");
        let wanted = args["run"].as_str().unwrap_or("");
        if !matches!(state, "new" | "doing" | "later" | "no") {
            return no(lang.t("Неизвестное состояние карточки", "Unknown card state"));
        }
        let gone = || no(lang.t("Этой карточки уже нет", "That card is gone"));
        let mut data = self.lock();
        let Some(run) = data.memory.run.as_mut() else { return gone() };
        if !wanted.is_empty() && wanted != run.id && wanted != run.mode && wanted != run.name {
            return gone();
        }
        let (mode_id, folder) = (run.mode.clone(), run.folder.clone());
        let Some(card) = run.cards.iter_mut().find(|c| c.id == card_id) else { return gone() };
        if state == "doing" {
            let card = card.clone();
            let rest = run.cards.iter().filter(|c| c.id != card.id && c.state != "no").cloned().collect();
            let from = Some(run.session.clone()).filter(|s| !s.is_empty());
            let Some(mut mode) = data.modes.iter().find(|m| m.id == mode_id).cloned() else {
                return no(lang.t("Нет такого режима", "No such mode"));
            };
            // Человек сам нажал «Сделать»: этому запуску можно править файлы.
            mode.edit = true;
            mode.folder = folder;
            let prompt = modes::card_prompt(&mode, &card, lang);
            let base = modes::Run { task: card.title.clone(), doing: Some(card), cards: rest, ..modes::Run::default() };
            return self.start(data, mode, prompt, from, base);
        }
        card.state = state.into();
        let title = card.title.clone();
        if state == "no" {
            data.memory.reject(&mode_id, &title);
        }
        self.save_memory(&data);
        self.emit_modes(&data);
        ok()
    }

    fn board_command(&self, name: &str, id: &str) -> Value {
        let lang = self.lang();
        let mut data = self.lock();
        let Some(task) = data.tasks.iter().find(|t| t.id == id).cloned() else {
            return no(lang.t("Такого задания уже нет", "That task is gone"));
        };
        if name == "board.open" {
            drop(data);
            let file = task.report.unwrap_or(task.spec);
            return match desktop::open_checked(&file) {
                Ok(()) => ok(),
                Err(e) => no(format!("{} {e}", lang.t("Не удалось открыть:", "Could not open:"))),
            };
        }
        if let Err(e) = desktop::copy(&task.line()) {
            return no(format!("{} {e}", lang.t("Не удалось скопировать:", "Could not copy:")));
        }
        data.sent.insert(task.id);
        self.save("board.json", &json!(data.sent));
        drop(data);
        self.rescan();
        json!({"ok": true, "line": self.lock().tasks.iter().find(|t| t.id == id).map(board::Task::line)})
    }
}

fn target_of(cfg: &Config, lang: Lang) -> Result<claude::Target, String> {
    let dir = cfg
        .claude_dir
        .clone()
        .or_else(|| std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from))
        .or_else(|| modes::home().map(|h| h.join(".claude")))
        .ok_or_else(|| lang.t("Не найдена папка Claude Code", "Claude Code folder not found").to_string())?;
    let hook = match &cfg.hook_path {
        Some(p) => p.clone(),
        None => std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name(if cfg!(windows) { "maestro-hook.exe" } else { "maestro-hook" }),
    };
    Ok(claude::Target {
        settings: dir.join("settings.json"),
        hook,
        data: cfg.data_dir.clone(),
        pipe: cfg.pipe.clone(),
    })
}

/// Убирает записи этой копии Maestro из настроек Claude Code без запуска программы.
/// `Ok(false)` — их там не было. Записи другой копии (пробная сборка) не трогаем.
pub fn remove_from_claude(data_dir: &std::path::Path) -> Result<bool, String> {
    let cfg = Config { data_dir: data_dir.to_path_buf(), ..Config::default() };
    let t = target_of(&cfg, Lang::En)?;
    if !claude::mine(&t, Lang::En)? {
        return Ok(false);
    }
    claude::disconnect(&t, Lang::En).map(|_| true)
}

/// Возвращает подключение, снятое при обновлении поверх старой версии.
pub fn return_to_claude(data_dir: &std::path::Path) -> Result<(), String> {
    let cfg = Config { data_dir: data_dir.to_path_buf(), ..Config::default() };
    claude::connect(&target_of(&cfg, Lang::En)?, Lang::En).map(|_| ())
}

impl Hub {
    pub fn start(config: Config, on_event: impl Fn(Value) + Send + Sync + 'static) -> Hub {
        let lang = Lang::parse(&config.language);
        let (out, events) = mpsc::channel();
        let emitter = std::thread::spawn(move || {
            while let Ok(Out::Event(e)) = events.recv() {
                on_event(e);
            }
        });
        let _ = fs::create_dir_all(&config.data_dir);
        let name = config.pipe.clone().unwrap_or_else(pipe::default_name);
        let (listener, failed) = match pipe::Listener::bind(&name) {
            Ok(l) => (Some(l), None),
            Err(e) => (None, Some(e)),
        };
        let mut sessions = Sessions::new(now_ms());
        let saved: Vec<Session> = Inner::load(&config, "sessions.json");
        sessions.restore(saved, lang, |s| {
            // Процесс жив, и журнал с тех пор молчал (долгая команда, ожидание)
            // или пишется прямо сейчас.
            let written = fs::metadata(&s.transcript).and_then(|m| m.modified()).ok();
            let silent = written.is_none_or(|t| {
                t.duration_since(SystemTime::UNIX_EPOCH).is_ok_and(|d| d.as_millis() as u64 <= s.seen + 5000)
            });
            let now = written.and_then(|t| t.elapsed().ok()).is_some_and(|d| d < Duration::from_secs(120));
            s.pid.is_some_and(desktop::alive) && (silent || now)
        });
        for s in sessions.map.values_mut() {
            read_title(s, now_ms());
        }
        let mut memory: modes::Memory = Inner::load(&config, "modes.json");
        // Режим, шедший при прошлом закрытии, уже не идёт.
        if let Some(run) = memory.run.as_mut().filter(|r| r.state == "running") {
            run.state = "stopped".into();
            run.step = String::new();
            run.finished_at = run.steps.last().map_or(run.started_at, |s| s.at);
        }
        let limits: Option<Value> = Inner::load(&config, "limits.json");
        let inner = Arc::new(Inner {
            data: Mutex::new(Data {
                sessions,
                limits,
                modes: modes::load(&config.modes_dir),
                memory,
                stop_run: None,
                tasks: Vec::new(),
                sent: Inner::load(&config, "board.json"),
            }),
            english: AtomicBool::new(config.language == "en"),
            open_chat: AtomicBool::new(config.open_chat),
            hide_in_front: AtomicBool::new(config.hide_in_front),
            dirs: Mutex::new([config.modes_dir.clone(), config.board_dir.clone()]),
            cfg: config,
            out,
            listener,
            stopping: AtomicBool::new(false),
            connections: AtomicUsize::new(0),
        });
        if let Ok(t) = inner.target() {
            let _ = claude::refresh(&t, lang);
        }
        {
            let mut data = inner.lock();
            data.tasks = board::scan(&inner.cfg.board_dir, &data.sent);
            data.sessions.tick(desktop::alive, lang, now_ms());
        }
        inner.emit_all();
        if let Some(e) = failed {
            let what = lang.t(
                "Claude Code не подключится: канал занят. Maestro уже запущен?",
                "Claude Code cannot connect: the channel is busy. Is Maestro already running?",
            );
            inner.emit(json!({"type": "error", "text": format!("{what} ({e})")}));
        }
        let (wake, stop) = mpsc::channel();
        let accept = Arc::clone(&inner);
        let watch = Arc::clone(&inner);
        let watcher_wake = wake.clone();
        let mut threads = vec![
            std::thread::spawn(move || watch.watch(stop, watcher_wake)),
            emitter,
        ];
        // Несколько ждущих экземпляров канала: хуки, пришедшие разом, не теряются.
        for _ in 0..ACCEPTORS {
            let me = Arc::clone(&accept);
            threads.push(std::thread::spawn(move || me.accept_loop()));
        }
        Hub { inner, threads: Mutex::new(threads), wake: Mutex::new(Some(wake)) }
    }

    pub fn command(&self, name: &str, args: Value) -> Value {
        let inner = &self.inner;
        match name {
            "ready" => {
                inner.emit_all();
                ok()
            }
            "ask.answer" | "ask.reply" | "ask.pass" => inner.answer(name, &args),
            "agent.focus" | "agent.folder" | "agent.hide" | "agent.say" => inner.agent_command(name, &args),
            "claude.preview" | "claude.connect" | "claude.disconnect" => inner.claude_command(name),
            "mode.run" => inner.run_mode(args["id"].as_str().unwrap_or(""), args["folder"].as_str()),
            "mode.folders" => {
                let mut recent: Vec<_> = inner.lock().sessions.map.values().map(|s| (s.seen, PathBuf::from(&s.cwd))).collect();
                recent.sort_by_key(|r| std::cmp::Reverse(r.0));
                let recent: Vec<PathBuf> = recent.into_iter().map(|r| r.1).collect();
                let list: Vec<Value> = modes::projects(&recent)
                    .iter()
                    .map(|p| json!({"path": p, "name": text::file_name(&p.to_string_lossy())}))
                    .collect();
                json!({"ok": true, "list": list})
            }
            "mode.stop" => {
                if let Some(stop) = &inner.lock().stop_run {
                    stop.store(true, Ordering::SeqCst);
                }
                ok()
            }
            "card.set" => inner.set_card(&args),
            "run.open" | "run.chat" | "run.file" | "run.undo" | "run.seen" => inner.run_command(name, &args),
            "board.copy" | "board.open" => inner.board_command(name, args["id"].as_str().unwrap_or("")),
            _ => no(format!("{} {name}", inner.lang().t("Неизвестная команда:", "Unknown command:"))),
        }
    }

    /// Новый язык и папки: перечитает их сразу, не теряя сеансов и ждущих вопросов.
    pub fn reconfigure(
        &self,
        modes_dir: PathBuf,
        board_dir: PathBuf,
        language: &str,
        open_chat: bool,
        hide_in_front: bool,
    ) {
        let inner = &self.inner;
        inner.open_chat.store(open_chat, Ordering::SeqCst);
        inner.hide_in_front.store(hide_in_front, Ordering::SeqCst);
        inner.english.store(language == "en", Ordering::SeqCst);
        *inner.dirs.lock().unwrap_or_else(|e| e.into_inner()) = [modes_dir, board_dir];
        inner.rescan();
        if let Some(w) = self.wake.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            let _ = w.send(());
        }
    }

    /// Идёт ли сейчас режим.
    pub fn busy(&self) -> bool {
        self.inner.lock().stop_run.is_some()
    }

    /// Есть ли в настройках Claude Code наши хуки.
    pub fn claude_connected(&self) -> bool {
        self.inner.target().is_ok_and(|t| claude::is_connected(&t))
    }

    /// Отпускает ждущие хуки, останавливает режим и свои потоки.
    pub fn stop(&self) {
        let inner = &self.inner;
        if inner.stopping.swap(true, Ordering::SeqCst) {
            return;
        }
        {
            let mut data = inner.lock();
            data.sessions.release_all();
            if let Some(stop) = &data.stop_run {
                stop.store(true, Ordering::SeqCst);
            }
        }
        // Режим должен успеть убить своё дерево, хуки — получить ответ.
        for _ in 0..100 {
            if inner.lock().stop_run.is_none() && inner.connections.load(Ordering::SeqCst) == 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        if let Some(l) = &inner.listener {
            // Каждый принимающий поток будится своим подключением.
            for _ in 0..ACCEPTORS * 2 {
                l.close();
            }
        }
        if let Some(wake) = self.wake.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = wake.send(());
        }
        let _ = inner.out.send(Out::Quit);
        let current = std::thread::current().id();
        for t in self.threads.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
            if t.thread().id() != current {
                let _ = t.join();
            }
        }
    }

    /// Состояния сеансов одной строкой — для проверок.
    pub fn states(&self) -> Vec<(String, &'static str)> {
        self.inner
            .lock()
            .sessions
            .map
            .values()
            .map(|s| {
                let state = match s.state {
                    State::Idle => "idle",
                    State::Working => "working",
                    State::Waiting => "waiting",
                    State::Done => "done",
                    State::Error => "error",
                };
                (s.id.clone(), state)
            })
            .collect()
    }
}

impl Drop for Hub {
    fn drop(&mut self) {
        self.stop();
    }
}
