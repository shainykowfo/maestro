//! Состояние сеансов и открытые просьбы. Без ввода-вывода: события на входе,
//! снимки на выходе.

use crate::text::{action, ask_text, cut, file_name, one_line, Lang};
use maestro_hook::{danger, safe_suggestions, Proc, Reply, Request, WAIT_SECS};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::mpsc::Sender;

/// Сколько разных человечков умеет рисовать студия (`LOOKS` в `ui/js/office.js`).
pub const LOOKS: u8 = 10;
const MAX_SESSIONS: usize = 40;
const MAX_STEPS: usize = 20;
const MAX_PLAN: usize = 60;
const MAX_WORDS: usize = 4000;
const MAX_ASKS: usize = 30;
/// Сколько держать оборвавшийся сеанс в списке.
const BROKEN_MS: u64 = 10 * 60_000;
/// Сеанс без известного процесса забывается после такой тишины.
const SILENT_MS: u64 = 12 * 3_600_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum State {
    #[default]
    Idle,
    Working,
    Waiting,
    Done,
    Error,
}

#[derive(Debug, Clone, Serialize)]
pub struct Step {
    pub text: String,
    pub at: u64,
}

impl Session {
    /// Ждать больше нечего: снова работает и говорит, чем занят.
    fn work_again(&mut self) {
        if self.state == State::Waiting {
            self.action = self.steps.last().map(|x| x.text.clone()).unwrap_or_default();
        }
        self.waiting_since = 0;
        self.state = State::Working;
    }

    /// Переход в ожидание: время ставится один раз, повторная просьба его не сдвигает.
    fn wait(&mut self, now: u64) {
        if self.state != State::Waiting || self.waiting_since == 0 {
            self.waiting_since = now;
        }
        self.state = State::Waiting;
    }

    /// Выход из ожидания в любое другое состояние.
    fn stop_waiting(&mut self) {
        self.waiting_since = 0;
    }
}

/// Поля с `skip` не пишутся на диск: это слова человека и модели.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub cwd: String,
    pub project: String,
    pub state: State,
    pub action: String,
    pub since: u64,
    /// Когда чат начал ждать ответа; 0 — не ждёт. Старые сохранения читаются без поля.
    #[serde(default)]
    pub waiting_since: u64,
    /// Облик человечка в студии: выдаётся один раз и не меняется, пока чат открыт.
    #[serde(default)]
    pub look: Option<u8>,
    pub model: String,
    pub transcript: String,
    pub pid: Option<u32>,
    pub procs: Vec<Proc>,
    pub seen: u64,
    #[serde(default)]
    pub hidden: bool,
    #[serde(skip)]
    pub title: String,
    #[serde(skip)]
    pub last_message: String,
    #[serde(skip)]
    pub steps: Vec<Step>,
    #[serde(skip)]
    pub subagents: BTreeSet<String>,
    /// Слова человека из Maestro, которые чат ещё не прочитал.
    #[serde(skip)]
    pub words: Vec<String>,
    /// План чата: пункт и где он (0 — впереди, 1 — сейчас, 2 — готов).
    #[serde(skip)]
    pub plan: Vec<(String, u8)>,
    /// План живёт только до следующего сообщения человека.
    #[serde(skip)]
    plan_short: bool,
    /// Сколько пунктов прежних планов уже убрано: номера задач идут подряд.
    #[serde(skip)]
    plan_base: usize,
    /// Когда последний раз читали название чата из его журнала.
    #[serde(skip)]
    pub title_at: u64,
    /// Время последнего события, начавшего или закрывшего ход: опоздавшие
    /// события инструментов старше него не считаются.
    #[serde(skip)]
    turn_at: u64,
    /// Когда закончился каждый помощник: опоздавшее событие его не вернёт.
    #[serde(skip)]
    closed: BTreeMap<String, u64>,
}

impl Session {
    /// Читает план из списков дел самого Claude Code.
    fn note_plan(&mut self, tool: &str, input: &Value) {
        let mark = |v: &Value| match v["status"].as_str() {
            Some("completed") => 2,
            Some("in_progress") => 1,
            _ => 0,
        };
        let short = tool == "update_plan" || tool.ends_with("__update_plan");
        let list = if tool == "TodoWrite" { &input["todos"] } else if short { &input["items"] } else { &Value::Null };
        if let Some(items) = list.as_array() {
            self.plan = items.iter().take(MAX_PLAN).map(|i| (one_line(i["content"].as_str().unwrap_or(""), 90), mark(i))).collect();
            self.plan_short = short;
        } else if short {
            for n in input["done"].as_array().into_iter().flatten().filter_map(Value::as_u64) {
                if let Some(p) = self.plan.get_mut((n as usize).wrapping_sub(1)) {
                    p.1 = 2;
                }
            }
            if input["advance"] == true {
                self.plan.iter_mut().filter(|p| p.1 == 1).for_each(|p| p.1 = 2);
            }
            let next = input["start"].as_u64().map(|n| (n as usize).wrapping_sub(1)).or_else(|| self.plan.iter().position(|p| p.1 == 0));
            if let Some(p) = next.filter(|_| !self.plan.iter().any(|p| p.1 == 1)).and_then(|n| self.plan.get_mut(n)) {
                p.1 = 1;
            }
        } else if tool == "TaskCreate" && self.plan.len() < MAX_PLAN {
            if self.plan_short {
                self.plan.clear();
                self.plan_short = false;
            }
            self.plan.push((one_line(input["subject"].as_str().unwrap_or(""), 90), 0));
        } else if tool == "TaskUpdate" && !self.plan_short {
            let id = input["taskId"].as_str().and_then(|t| t.parse::<usize>().ok()).unwrap_or(0);
            if let Some(p) = self.plan.get_mut(id.wrapping_sub(self.plan_base + 1)) {
                if input["status"].is_string() {
                    p.1 = mark(input);
                }
            }
        }
    }

    /// Новое сообщение человека: сделанный или одноразовый план больше не нужен.
    fn fresh_plan(&mut self) {
        if self.plan_short || self.plan.iter().all(|p| p.1 == 2) {
            self.plan_base += if self.plan_short { 0 } else { self.plan.len() };
            self.plan.clear();
            self.plan_short = false;
        }
    }

    fn plan_json(&self) -> Value {
        let now = self.plan.iter().find(|p| p.1 == 1).or_else(|| self.plan.iter().find(|p| p.1 == 0));
        json!({"done": self.plan.iter().filter(|p| p.1 == 2).count(), "total": self.plan.len(), "now": now.map(|p| &p.0)})
    }

    fn helper(&mut self, id: String, at: u64) {
        if self.closed.get(&id).is_none_or(|end| *end < at) {
            self.subagents.insert(id);
        }
    }
}

pub struct Ask {
    pub id: String,
    pub session: String,
    pub project: String,
    pub tool: String,
    pub text: String,
    pub detail: String,
    pub danger: bool,
    pub always: bool,
    pub expires_at: u64,
    /// Пусто у просьб о разрешении.
    pub questions: Vec<Value>,
    pub input_hash: String,
    /// Когда просьба задана и кем из помощников (`None` — основным).
    pub at: u64,
    pub agent: Option<String>,
    pub tx: Sender<Reply>,
}

#[derive(Default)]
pub struct Changes {
    pub agents: bool,
    pub asks: bool,
}

#[derive(Default)]
pub struct Sessions {
    pub map: BTreeMap<String, Session>,
    pub asks: Vec<Ask>,
    counter: u64,
    /// Недавно закрытые сеансы и время закрытия.
    ended: VecDeque<(String, u64)>,
    /// Отличает просьбы этого запуска программы от прошлых.
    run: u64,
}

impl Sessions {
    pub fn new(run: u64) -> Sessions {
        Sessions { run, ..Sessions::default() }
    }

    /// Свободный облик: у чатов рядом разные лица, пока обликов хватает.
    fn free_look(&self, id: &str) -> u8 {
        let mut used = [0u32; LOOKS as usize];
        for s in self.map.values() {
            if let Some(n) = s.look.and_then(|l| used.get_mut(l as usize)) {
                // спрятанный чат может вернуться, но видимые важнее
                *n += if s.hidden { 1 } else { 100 };
            }
        }
        let first = id.encode_utf16().fold(2166136261u32, |h, c| (h ^ c as u32).wrapping_mul(16777619));
        let first = (first ^ (first >> 15)) % LOOKS as u32;
        (0..LOOKS as u32).map(|i| ((first + i) % LOOKS as u32) as u8).min_by_key(|l| used[*l as usize]).unwrap_or(0)
    }

    fn entry(&mut self, req: &Request, id: &str, now: u64) -> &mut Session {
        if !self.map.contains_key(id) && self.map.len() >= MAX_SESSIONS {
            let oldest = self.map.values().min_by_key(|s| s.seen).map(|s| s.id.clone());
            if let Some(old) = oldest {
                self.map.remove(&old);
            }
        }
        let look = if self.map.contains_key(id) { None } else { Some(self.free_look(id)) };
        let s = self.map.entry(id.to_string()).or_insert_with(|| Session {
            id: id.to_string(),
            look,
            since: now,
            ..Session::default()
        });
        let ev = &req.event;
        s.seen = now;
        if let Some(cwd) = ev["cwd"].as_str() {
            // Папка проекта — та, с которой сеанс начался.
            if s.cwd.is_empty() {
                s.cwd = cwd.to_string();
                s.project = one_line(&file_name(cwd), 40);
            }
        }
        if let Some(m) = ev["model"].as_str() {
            s.model = one_line(m, 60);
        }
        if let Some(t) = ev["transcript_path"].as_str() {
            s.transcript = t.to_string();
        }
        if !req.procs.is_empty() {
            s.procs = req.procs.clone();
            s.pid = session_pid(&req.procs);
        }
        s
    }

    /// Отпускает подходящие просьбы: на них уже ответили в другом месте.
    fn release(&mut self, pick: impl Fn(&Ask) -> bool) -> bool {
        let before = self.asks.len();
        self.asks.retain(|a| {
            let gone = pick(a);
            if gone {
                let _ = a.tx.send(Reply::of("pass"));
            }
            !gone
        });
        before != self.asks.len()
    }

    /// Убирает просьбу по номеру и отдаёт её.
    pub fn take(&mut self, id: &str) -> Option<Ask> {
        let i = self.asks.iter().position(|a| a.id == id)?;
        let ask = self.asks.remove(i);
        self.resume(&ask.session);
        Some(ask)
    }

    /// Просьб у сеанса больше нет — он снова работает.
    fn resume(&mut self, session: &str) {
        if self.asks.iter().any(|a| a.session == session) {
            return;
        }
        if let Some(s) = self.map.get_mut(session) {
            if s.state == State::Waiting {
                s.work_again();
            }
        }
    }

    /// Человек пишет работающему чату: слова ждут, пока чат закончит ответ.
    pub fn say(&mut self, id: &str, text: &str, lang: Lang) -> Result<(), &'static str> {
        let Some(s) = self.map.get_mut(id) else {
            return Err(lang.t("Такого сеанса уже нет", "That session is gone"));
        };
        if !matches!(s.state, State::Working | State::Waiting) {
            return Err(lang.t("Чат уже закончил — открой его и напиши там", "This chat has finished: open it and write there"));
        }
        let text = cut(text.trim(), MAX_WORDS);
        if text.is_empty() {
            return Err(lang.t("Нечего отправить", "Nothing to send"));
        }
        if s.words.len() >= 10 {
            return Err(lang.t("Очередь сообщений заполнена", "Message queue is full"));
        }
        s.words.push(text);
        Ok(())
    }

    /// Чат собрался закончить, а слова ещё не прочитаны: отдаём их, и он продолжает.
    pub fn hand_over(&mut self, id: &str, lang: Lang, now: u64) -> Option<String> {
        let s = self.map.get_mut(id).filter(|s| !s.words.is_empty())?;
        let words = std::mem::take(&mut s.words).join("\n\n");
        s.work_again();
        s.action = lang.t("Читает твоё сообщение", "Reading your message").into();
        s.steps.push(Step { text: s.action.clone(), at: now });
        if s.steps.len() > MAX_STEPS {
            s.steps.remove(0);
        }
        s.seen = now;
        let head = lang.t(
            "Пока ты работал, пользователь написал тебе через Maestro:",
            "While you were working, the user sent you this through Maestro:",
        );
        Some(format!("{head}\n\n{words}"))
    }

    pub fn apply(&mut self, req: &Request, lang: Lang, now: u64) -> Changes {
        let ev = &req.event;
        let mut ch = Changes::default();
        let name = ev["hook_event_name"].as_str().unwrap_or("");
        let id = ev["session_id"].as_str().unwrap_or("");
        if id.is_empty() || id.len() > 100 {
            return ch;
        }
        let tool = ev["tool_name"].as_str().unwrap_or("");
        let input = &ev["tool_input"];
        let agent = ev["agent_id"].as_str().map(|a| cut(a, 80));
        let at = req.at;
        // Фоновые хуки приходят не по порядку: запущенное до конца сеанса или
        // хода уже ничего не меняет и новых просьб не снимает.
        if self.ended.iter().any(|(i, end)| i == id && at <= *end) {
            return ch;
        }
        let turn_bound = !matches!(name, "SessionStart" | "SessionEnd" | "SubagentStop" | "PermissionRequest");
        if turn_bound && self.map.get(id).is_some_and(|s| at < s.turn_at) {
            if let (Some(s), Some(prompt)) = (self.map.get_mut(id), ev["prompt"].as_str()) {
                if s.title.is_empty() && !prompt.trim_start().starts_with('<') {
                    s.title = one_line(prompt, 80);
                    ch.agents = true;
                }
            }
            return ch;
        }
        // Событие снимает только просьбы, заданные до него.
        let mine = move |a: &Ask| a.session == id && a.at <= at;

        match name {
            "SessionStart" => {
                let compact = ev["source"] == "compact";
                let s = self.entry(req, id, now);
                s.hidden = false;
                if !compact {
                    s.state = State::Idle;
                    s.action = String::new();
                    s.since = now;
                    s.stop_waiting();
                    s.subagents.clear();
                }
                ch.agents = true;
                if !compact {
                    ch.asks = self.release(mine);
                }
            }
            "UserPromptSubmit" => {
                let helpers = self.map.get(id).is_some_and(|s| !s.subagents.is_empty());
                ch.asks = self.release(|a| mine(a) && (!helpers || a.agent.is_none()));
                let s = self.entry(req, id, now);
                let prompt = ev["prompt"].as_str().unwrap_or("").trim_start();
                // Служебные сообщения начинаются с тега — это не название.
                if s.title.is_empty() && !prompt.starts_with('<') {
                    s.title = one_line(prompt, 80);
                }
                let was_waiting = s.waiting_since;
                s.state = State::Working;
                s.stop_waiting();
                s.hidden = false;
                s.action = lang.t("Думает", "Thinking").into();
                s.since = now;
                s.steps.clear();
                s.last_message.clear();
                s.fresh_plan();
                s.turn_at = at;
                self.keep_waiting(id, lang, now, was_waiting);
                ch.agents = true;
            }
            "PreToolUse" => {
                let s = self.entry(req, id, now);
                let text = action(tool, input, lang);
                if s.state != State::Working && s.state != State::Waiting {
                    s.since = now;
                }
                if s.state != State::Waiting {
                    s.state = State::Working;
                    s.stop_waiting();
                }
                match agent {
                    Some(a) => s.helper(a, at),
                    None => s.note_plan(tool, input),
                }
                s.action.clone_from(&text);
                if s.steps.last().is_none_or(|x| x.text != text) {
                    s.steps.push(Step { text, at: now });
                    if s.steps.len() > MAX_STEPS {
                        s.steps.remove(0);
                    }
                }
                ch.agents = true;
            }
            "PostToolUse" | "PostToolUseFailure" => {
                let hash = &req.input_hash;
                ch.asks = self.release(|a| {
                    mine(a) && a.tool == tool && (tool == "AskUserQuestion" || a.input_hash == *hash)
                });
                let waiting = self.asks.iter().any(|a| a.session == id);
                let s = self.entry(req, id, now);
                if ev["is_interrupt"] == true {
                    s.state = State::Idle;
                    s.stop_waiting();
                    s.action = lang.t("Остановлен", "Stopped").into();
                    s.turn_at = at;
                } else if !waiting {
                    s.work_again();
                }
                ch.agents = true;
            }
            "PermissionRequest" => {
                // Сама просьба заводится в `ask`: ей нужен канал ответа.
                let s = self.entry(req, id, now);
                s.wait(now);
                s.hidden = false;
                s.action = if tool == "AskUserQuestion" {
                    lang.t("Задал вопрос", "Asked a question").into()
                } else {
                    lang.t("Ждёт разрешения", "Waiting for permission").into()
                };
                ch.agents = true;
            }
            "Notification" => {
                let kind = ev["notification_type"].as_str().unwrap_or("");
                let s = self.entry(req, id, now);
                match kind {
                    "permission_prompt" => {
                        s.wait(now);
                        s.action = lang.t("Ждёт разрешения", "Waiting for permission").into();
                        ch.agents = true;
                    }
                    "elicitation_dialog" | "elicitation_url_dialog" | "agent_needs_input" => {
                        s.wait(now);
                        s.action = lang.t("Ждёт ответа", "Waiting for you").into();
                        ch.agents = true;
                    }
                    // Claude давно закончил, а мы это пропустили.
                    "idle_prompt" if matches!(s.state, State::Working | State::Waiting) => {
                        s.state = State::Done;
                        s.stop_waiting();
                        s.action = lang.t("Готово", "Done").into();
                        s.since = now;
                        s.turn_at = at;
                        ch.agents = true;
                        ch.asks = self.release(mine);
                    }
                    _ => {}
                }
            }
            "SubagentStart" => {
                let s = self.entry(req, id, now);
                if let Some(a) = agent {
                    s.helper(a, at);
                }
                ch.agents = true;
            }
            "SubagentStop" => {
                let s = self.entry(req, id, now);
                if let Some(a) = agent {
                    ch.agents = s.subagents.remove(&a);
                    if s.closed.len() >= 100 {
                        s.closed.pop_first();
                    }
                    s.closed.insert(a, at);
                }
            }
            "Stop" => {
                let helpers = ev["background_tasks"].as_array().is_some_and(|tasks| {
                    tasks
                        .iter()
                        .any(|t| matches!(t["type"].as_str(), Some("subagent" | "workflow" | "teammate")))
                });
                // Фоновый помощник всё ещё ждёт человека — его просьбу не трогаем.
                ch.asks = self.release(|a| mine(a) && (!helpers || a.agent.is_none()));
                let s = self.entry(req, id, now);
                let was_waiting = s.waiting_since;
                s.turn_at = at;
                s.last_message = cut(ev["last_assistant_message"].as_str().unwrap_or("").trim(), 400);
                if helpers {
                    s.state = State::Working;
                    s.stop_waiting();
                    s.action = lang.t("Ждёт помощников", "Waiting for helpers").into();
                } else {
                    s.state = State::Done;
                    s.stop_waiting();
                    s.action = lang.t("Готово", "Done").into();
                    s.since = now;
                    s.subagents.clear();
                }
                self.keep_waiting(id, lang, now, was_waiting);
                ch.agents = true;
            }
            "StopFailure" => {
                ch.asks = self.release(mine);
                let s = self.entry(req, id, now);
                s.turn_at = at;
                s.state = State::Error;
                s.stop_waiting();
                s.since = now;
                s.subagents.clear();
                s.action = match ev["error"].as_str().unwrap_or("") {
                    "rate_limit" => lang.t("Кончился лимит", "Rate limit reached"),
                    "authentication_failed" | "oauth_org_not_allowed" => lang.t("Нужно войти заново", "Sign in again"),
                    "billing_error" | "account_on_hold" => lang.t("Проблема с оплатой", "Billing problem"),
                    "server_error" => lang.t("Сервер не отвечает", "Server error"),
                    "max_output_tokens" => lang.t("Ответ слишком длинный", "Reply was too long"),
                    _ => lang.t("Ошибка запроса", "Request failed"),
                }
                .into();
                ch.agents = true;
            }
            "Interrupt" => {
                ch.asks = self.release(mine);
                let s = self.entry(req, id, now);
                s.turn_at = at;
                s.state = State::Idle;
                s.stop_waiting();
                s.action = lang.t("Остановлен", "Stopped").into();
                s.since = now;
                s.subagents.clear();
                ch.agents = true;
            }
            "SessionEnd" => {
                ch.asks = self.release(|a| a.session == id);
                ch.agents = self.map.remove(id).is_some();
                if self.ended.len() >= 100 {
                    self.ended.pop_front();
                }
                self.ended.push_back((id.to_string(), at));
            }
            _ => {}
        }
        ch
    }

    /// Пока есть просьба, сеанс ждёт, что бы ни говорило событие.
    fn keep_waiting(&mut self, session: &str, lang: Lang, now: u64, was_waiting: u64) {
        if !self.asks.iter().any(|a| a.session == session) {
            return;
        }
        if let Some(s) = self.map.get_mut(session) {
            let kept = if was_waiting != 0 { was_waiting } else { now };
            if s.state != State::Waiting || s.waiting_since == 0 {
                s.waiting_since = kept;
            }
            s.state = State::Waiting;
            s.action = lang.t("Ждёт разрешения", "Waiting for permission").into();
        }
    }

    /// Заводит просьбу по `PermissionRequest`. Ответ придёт в `tx`.
    /// `skip` — не показывать просьбу в острове для этого сеанса.
    pub fn ask(
        &mut self,
        req: &Request,
        tx: Sender<Reply>,
        lang: Lang,
        now: u64,
        skip: impl Fn(&Session) -> bool,
    ) -> Option<String> {
        let ev = &req.event;
        let id = ev["session_id"].as_str()?;
        let tool = ev["tool_name"].as_str().unwrap_or("");
        let input = &ev["tool_input"];
        if self.map.get(id).is_some_and(|s| skip(s)) {
            return None;
        }
        let project = self.map.get(id)?.project.clone();
        if self.asks.len() >= MAX_ASKS {
            return None;
        }
        let questions: Vec<Value> = if tool == "AskUserQuestion" {
            let list = input["questions"].as_array()?;
            // Обрезанный вопрос нельзя вернуть обратно под тем же текстом.
            if list.is_empty() || list.iter().any(|q| q["question"].as_str().is_none_or(|t| t.contains(" … "))) {
                return None;
            }
            list.clone()
        } else {
            Vec::new()
        };
        let (text, detail) = ask_text(tool, input, lang);
        // Показанное не целиком не разрешается «навсегда».
        let danger = req.danger || danger::is_dangerous(tool, input) || text.contains(" … ");
        self.counter += 1;
        let ask_id = format!("a{}-{}", self.run, self.counter);
        self.asks.push(Ask {
            id: ask_id.clone(),
            session: id.to_string(),
            project,
            tool: tool.to_string(),
            text,
            detail,
            danger,
            always: !danger && questions.is_empty() && !safe_suggestions(ev).is_empty(),
            expires_at: now + WAIT_SECS * 1000,
            questions,
            input_hash: req.input_hash.clone(),
            at: req.at,
            agent: ev["agent_id"].as_str().map(|a| cut(a, 80)),
            tx,
        });
        Some(ask_id)
    }

    /// Просьба пропала без ответа: хук отключился или время вышло.
    pub fn drop_ask(&mut self, ask_id: &str) -> bool {
        self.take(ask_id).is_some()
    }

    /// Проверка живых процессов и старых просьб.
    pub fn tick(&mut self, alive: impl Fn(u32) -> bool, lang: Lang, now: u64) -> Changes {
        let mut ch = Changes { agents: false, asks: self.release(|a| a.expires_at <= now) };
        let mut gone = Vec::new();
        let mut dead = Vec::new();
        for s in self.map.values_mut() {
            match s.pid {
                Some(pid) if !alive(pid) => {
                    dead.push(s.id.clone());
                    s.pid = None;
                    s.procs.clear();
                    s.subagents.clear();
                    if matches!(s.state, State::Working | State::Waiting) {
                        s.state = State::Error;
                        s.stop_waiting();
                        s.action = lang.t("Сеанс оборвался", "Session was cut off").into();
                        s.since = now;
                        ch.agents = true;
                    } else {
                        gone.push(s.id.clone());
                    }
                }
                Some(_) => {}
                None => {
                    let broken = s.state == State::Error && now.saturating_sub(s.since) > BROKEN_MS;
                    if broken || now.saturating_sub(s.seen) > SILENT_MS {
                        gone.push(s.id.clone());
                    }
                }
            }
        }
        for id in dead {
            ch.asks |= self.release(|a| a.session == id);
        }
        for id in gone {
            self.map.remove(&id);
            ch.asks |= self.release(|a| a.session == id);
            ch.agents = true;
        }
        ch
    }

    /// Всё, что ждёт, отпустить: программа закрывается.
    pub fn release_all(&mut self) {
        self.release(|_| true);
    }

    pub fn agents_json(&self, can_focus: impl Fn(&Session) -> bool) -> Value {
        let mut list: Vec<&Session> = self.map.values().filter(|s| !s.hidden).collect();
        let rank = |s: &Session| match s.state {
            State::Waiting => 0,
            State::Working => 1,
            State::Error => 2,
            State::Done => 3,
            State::Idle => 4,
        };
        list.sort_by_key(|s| (rank(s), std::cmp::Reverse(s.since)));
        let list: Vec<Value> = list
            .into_iter()
            .map(|s| {
                let mut o = json!({
                    "id": s.id, "project": s.project, "cwd": s.cwd, "state": s.state,
                    "since": s.since, "waiting_since": s.waiting_since, "look": s.look, "steps": s.steps, "subagents": s.subagents.len(),
                    "canFocus": can_focus(s),
                });
                for (key, value) in [
                    ("title", &s.title),
                    ("action", &s.action),
                    ("model", &s.model),
                    ("lastMessage", &s.last_message),
                ] {
                    if !value.is_empty() {
                        o[key] = json!(value);
                    }
                }
                if !s.plan.is_empty() {
                    o["plan"] = s.plan_json();
                }
                if !s.words.is_empty() {
                    o["words"] = json!(s.words.len());
                }
                o
            })
            .collect();
        json!({"type": "agents", "list": list})
    }

    pub fn asks_json(&self) -> Value {
        let list: Vec<Value> = self
            .asks
            .iter()
            .map(|a| {
                if a.questions.is_empty() {
                    json!({"id": a.id, "session": a.session, "project": a.project, "kind": "permission",
                        "tool": a.tool, "text": a.text, "detail": a.detail, "danger": a.danger,
                        "always": a.always, "expiresAt": a.expires_at})
                } else {
                    json!({"id": a.id, "session": a.session, "project": a.project, "kind": "question",
                        "questions": a.questions, "expiresAt": a.expires_at})
                }
            })
            .collect();
        json!({"type": "ask", "list": list})
    }

    /// Для файла на диске: без слов человека и модели.
    pub fn to_disk(&self) -> Value {
        json!(self.map.values().collect::<Vec<_>>())
    }

    /// Восстановление после перезапуска. `keep` — можно ли верить, что сеанс
    /// всё ещё занят тем же, чем при закрытии программы.
    pub fn restore(&mut self, saved: Vec<Session>, lang: Lang, keep: impl Fn(&Session) -> bool) {
        for mut s in saved.into_iter().take(MAX_SESSIONS) {
            if matches!(s.state, State::Working | State::Waiting) && !keep(&s) {
                s.state = State::Idle;
                s.stop_waiting();
                s.action = lang.t("Простаивает", "Idle").into();
            } else if s.state == State::Waiting && s.waiting_since == 0 {
                s.waiting_since = s.since;
            }
            if s.look.is_none_or(|l| l >= LOOKS) {
                s.look = Some(self.free_look(&s.id));
            }
            self.map.insert(s.id.clone(), s);
        }
    }
}

/// Процесс самого Claude Code среди родителей хука.
fn session_pid(procs: &[Proc]) -> Option<u32> {
    procs
        .iter()
        .find(|p| {
            let path = p.name.to_lowercase();
            let n = path.rsplit('/').next().unwrap_or(&path);
            // на Mac и Linux файл программы называется номером версии: `…/claude/versions/2.1.0`
            n.starts_with("claude") || n.starts_with("node") || path.contains("/claude/versions/")
        })
        // оболочка, через которую вызван хук, живёт мгновение: по ней сеанс казался бы оборванным
        .or_else(|| procs.iter().find(|p| !matches!(p.name.rsplit('/').next(), Some("sh" | "bash" | "zsh" | "dash" | "-zsh" | "-bash"))))
        .map(|p| p.pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_is_found_by_its_version_folder() {
        let p = |pid, name: &str| Proc { pid, name: name.into() };
        let sh = p(5, "/bin/sh");
        assert_eq!(session_pid(&[sh.clone(), p(6, "/Users/me/.local/share/claude/versions/2.1.0"), p(7, "-zsh")]), Some(6));
        assert_eq!(session_pid(&[sh.clone(), p(8, "Code Helper")]), Some(8));
        assert_eq!(session_pid(&[sh]), None);
    }
    use maestro_hook::build_request;
    use std::sync::mpsc::channel;

    fn req(at: u64, v: Value) -> Request {
        let procs = vec![Proc { pid: 77, name: "claude.exe".into() }];
        build_request("event", &v, at, procs)
    }

    fn ev(name: &str, id: &str) -> Value {
        json!({"hook_event_name": name, "session_id": id, "cwd": "C:\\p\\Voxly"})
    }

    fn state(s: &Sessions, id: &str) -> Option<State> {
        s.map.get(id).map(|x| x.state)
    }

    #[test]
    fn late_events_do_not_revive_a_finished_turn() {
        let mut s = Sessions::new(1);
        s.apply(&req(10, ev("UserPromptSubmit", "a")), Lang::Ru, 10);
        s.apply(&req(30, ev("Stop", "a")), Lang::Ru, 30);
        let mut late = ev("PreToolUse", "a");
        late["tool_name"] = json!("Read");
        s.apply(&req(20, late), Lang::Ru, 31);
        assert_eq!(state(&s, "a"), Some(State::Done));
    }

    #[test]
    fn words_wait_for_the_end_of_the_answer() {
        let mut s = Sessions::new(1);
        s.apply(&req(1, ev("UserPromptSubmit", "a")), Lang::Ru, 1);
        assert!(s.hand_over("a", Lang::Ru, 2).is_none());
        let empty = s.say("a", "  ", Lang::Ru).unwrap_err();
        assert_eq!(empty, "Нечего отправить");
        assert_eq!(s.say("b", "x", Lang::Ru).unwrap_err(), "Такого сеанса уже нет");
        s.say("a", "проверь тесты", Lang::Ru).unwrap();
        s.say("a", "и собери", Lang::Ru).unwrap();
        assert_eq!(s.agents_json(|_| true)["list"][0]["words"], 2);
        let text = s.hand_over("a", Lang::Ru, 3).unwrap();
        assert!(text.ends_with("проверь тесты\n\nи собери"), "{text}");
        assert!(s.hand_over("a", Lang::Ru, 4).is_none());
        assert_eq!(state(&s, "a"), Some(State::Working));
        for n in 0..10 {
            s.say("a", &format!("сообщение {n}"), Lang::Ru).unwrap();
        }
        let full = s.say("a", "лишнее", Lang::Ru).unwrap_err();
        assert_ne!(full, empty);
        assert_eq!(full, "Очередь сообщений заполнена");
        s.apply(&req(5, ev("Stop", "a")), Lang::Ru, 5);
        assert!(s.say("a", "ещё", Lang::Ru).is_err());
    }

    #[test]
    fn plan_follows_the_lists_of_claude() {
        let mut s = Sessions::new(1);
        let use_tool = |s: &mut Sessions, at: u64, tool: &str, input: Value| {
            let mut e = ev("PreToolUse", "a");
            e["tool_name"] = json!(tool);
            e["tool_input"] = input;
            s.apply(&req(at, e), Lang::Ru, at);
            s.agents_json(|_| true)["list"][0]["plan"].clone()
        };
        let p = use_tool(&mut s, 1, "TodoWrite", json!({"todos": [{"content": "один", "status": "completed"}, {"content": "два", "status": "in_progress"}]}));
        assert_eq!(p, json!({"done": 1, "total": 2, "now": "два"}));
        let p = use_tool(&mut s, 2, "mcp__x__update_plan", json!({"items": [{"content": "а", "status": "in_progress"}, {"content": "б", "status": "pending"}]}));
        assert_eq!(p, json!({"done": 0, "total": 2, "now": "а"}));
        let p = use_tool(&mut s, 3, "mcp__x__update_plan", json!({"advance": true}));
        assert_eq!(p, json!({"done": 1, "total": 2, "now": "б"}));
        s.apply(&req(4, ev("UserPromptSubmit", "a")), Lang::Ru, 4);
        assert!(s.map["a"].plan.is_empty());
        use_tool(&mut s, 5, "TaskCreate", json!({"subject": "раз"}));
        use_tool(&mut s, 6, "TaskUpdate", json!({"taskId": "1", "status": "completed"}));
        s.apply(&req(7, ev("UserPromptSubmit", "a")), Lang::Ru, 7);
        use_tool(&mut s, 8, "TaskCreate", json!({"subject": "два"}));
        let p = use_tool(&mut s, 9, "TaskUpdate", json!({"taskId": "2", "status": "in_progress"}));
        assert_eq!(p, json!({"done": 0, "total": 1, "now": "два"}));
    }

    #[test]
    fn dead_process_without_session_end() {
        let mut s = Sessions::new(1);
        s.apply(&req(1, ev("UserPromptSubmit", "busy")), Lang::Ru, 1);
        s.apply(&req(2, ev("SessionStart", "quiet")), Lang::Ru, 2);
        let (tx, rx) = channel();
        let mut ask = ev("PermissionRequest", "busy");
        ask["tool_name"] = json!("Bash");
        ask["tool_input"] = json!({"command": "ls"});
        let r = req(3, ask);
        s.apply(&r, Lang::Ru, 3);
        assert!(s.ask(&r, tx, Lang::Ru, 3, |_| false).is_some());
        let ch = s.tick(|_| false, Lang::Ru, 100);
        assert!(ch.agents);
        assert_eq!(state(&s, "busy"), Some(State::Error));
        assert_eq!(state(&s, "quiet"), None);
        s.tick(|_| false, Lang::Ru, 100 + BROKEN_MS + 1);
        assert!(s.map.is_empty() && s.asks.is_empty());
        assert_eq!(rx.try_recv().map(|r| r.decision).ok().as_deref(), Some("pass"));
    }

    #[test]
    fn expired_ask_is_released() {
        let mut s = Sessions::new(1);
        let mut ask = ev("PermissionRequest", "a");
        ask["tool_name"] = json!("Bash");
        ask["tool_input"] = json!({"command": "rm -rf x"});
        ask["permission_suggestions"] = json!([{"type": "addRules", "behavior": "allow",
            "rules": [{"toolName": "Bash", "ruleContent": "rm -rf x"}], "destination": "localSettings"}]);
        let r = req(1, ask);
        s.apply(&r, Lang::Ru, 1);
        let (tx, rx) = channel();
        s.ask(&r, tx, Lang::Ru, 1, |_| false);
        assert!(s.asks[0].danger && !s.asks[0].always);
        assert!(s.tick(|_| true, Lang::Ru, 1 + WAIT_SECS * 1000).asks);
        assert_eq!(rx.try_recv().map(|r| r.decision).ok().as_deref(), Some("pass"));
    }

    #[test]
    fn ask_is_skipped_when_the_chat_window_is_in_front() {
        let mut s = Sessions::new(1);
        let mut ask = ev("PermissionRequest", "a");
        ask["tool_name"] = json!("Bash");
        ask["tool_input"] = json!({"command": "ls"});
        let r = req(1, ask);
        s.apply(&r, Lang::Ru, 1);
        let (tx, _rx) = channel();
        assert!(s.ask(&r, tx.clone(), Lang::Ru, 1, |s| s.id == "a").is_none());
        assert!(s.asks.is_empty());
        assert!(s.ask(&r, tx, Lang::Ru, 1, |_| false).is_some());
        assert_eq!(s.asks.len(), 1);
    }

    #[test]
    fn request_and_answer_text_never_reach_the_disk() {
        let mut s = Sessions::new(1);
        let mut p = ev("UserPromptSubmit", "a");
        p["prompt"] = json!("СЕКРЕТНАЯ-ПРОСЬБА");
        s.apply(&req(1, p), Lang::Ru, 1);
        let mut t = ev("PreToolUse", "a");
        t["tool_name"] = json!("Bash");
        t["tool_input"] = json!({"command": "echo СЕКРЕТНАЯ-КОМАНДА", "description": "СЕКРЕТНОЕ-ЗАЧЕМ"});
        s.apply(&req(2, t), Lang::Ru, 2);
        let mut stop = ev("Stop", "a");
        stop["last_assistant_message"] = json!("СЕКРЕТНЫЙ-ОТВЕТ");
        s.apply(&req(3, stop), Lang::Ru, 3);
        let disk = s.to_disk().to_string();
        assert!(!disk.contains("СЕКРЕТН"), "{disk}");
        let saved: Vec<Session> = serde_json::from_str(&disk).unwrap();
        let mut again = Sessions::new(2);
        again.restore(saved, Lang::Ru, |_| false);
        assert_eq!(state(&again, "a"), Some(State::Done));
    }

    #[test]
    fn old_events_change_nothing() {
        let mut s = Sessions::new(1);
        s.apply(&req(10, ev("UserPromptSubmit", "a")), Lang::Ru, 10);
        s.apply(&req(30, ev("Stop", "a")), Lang::Ru, 30);
        // Опоздавшая просьба человека того же хода не оживляет сеанс.
        s.apply(&req(20, ev("UserPromptSubmit", "a")), Lang::Ru, 31);
        assert_eq!(state(&s, "a"), Some(State::Done));
        // Старый Stop не снимает новую просьбу.
        let mut ask = ev("PermissionRequest", "a");
        ask["tool_name"] = json!("Bash");
        ask["tool_input"] = json!({"command": "ls"});
        let r = req(50, ask);
        s.apply(&r, Lang::Ru, 50);
        let (tx, _rx) = channel();
        s.ask(&r, tx, Lang::Ru, 50, |_| false);
        s.apply(&req(40, ev("Stop", "a")), Lang::Ru, 51);
        assert_eq!((s.asks.len(), state(&s, "a")), (1, Some(State::Waiting)));
        // Помощник, уже закончивший, и закрытый сеанс не возвращаются.
        let mut helper = ev("SubagentStart", "a");
        helper["agent_id"] = json!("h");
        let mut over = helper.clone();
        over["hook_event_name"] = json!("SubagentStop");
        s.apply(&req(70, over), Lang::Ru, 70);
        s.apply(&req(60, helper), Lang::Ru, 71);
        assert!(s.map["a"].subagents.is_empty());
        s.apply(&req(80, ev("SessionEnd", "a")), Lang::Ru, 80);
        s.apply(&req(75, ev("PreToolUse", "a")), Lang::Ru, 81);
        assert!(s.map.is_empty() && s.asks.is_empty());
    }

    #[test]
    fn chats_next_to_each_other_look_different() {
        let mut s = Sessions::new(1);
        let look = |s: &Sessions, id: &str| s.map[id].look.unwrap();
        for i in 0..LOOKS {
            s.apply(&req(10, ev("UserPromptSubmit", &format!("chat-{i}"))), Lang::Ru, 10);
        }
        let all: BTreeSet<u8> = s.map.values().filter_map(|x| x.look).collect();
        assert_eq!(all.len(), LOOKS as usize);
        // Облик не меняется, когда чат продолжает работу и когда рядом появляются новые.
        let was = look(&s, "chat-3");
        s.apply(&req(20, ev("UserPromptSubmit", "extra")), Lang::Ru, 20);
        s.apply(&req(30, ev("UserPromptSubmit", "chat-3")), Lang::Ru, 30);
        assert_eq!(look(&s, "chat-3"), was);
        assert!(look(&s, "extra") < LOOKS);
        // После перезапуска — те же лица; старое сохранение без облика получает свободный.
        let mut saved: Vec<Session> = serde_json::from_value(s.to_disk()).unwrap();
        saved.retain(|x| x.id != "extra");
        saved[0].look = None;
        let mut again = Sessions::new(2);
        again.restore(saved, Lang::Ru, |_| true);
        assert_eq!(look(&again, "chat-3"), was);
        assert_eq!(again.map.values().filter_map(|x| x.look).collect::<BTreeSet<u8>>().len(), LOOKS as usize);
    }

    #[test]
    fn waiting_since_is_set_once_and_cleared_on_answer() {
        let mut s = Sessions::new(1);
        let ws = |s: &Sessions| s.agents_json(|_| true)["list"][0]["waiting_since"].as_u64().unwrap();
        s.apply(&req(10, ev("UserPromptSubmit", "a")), Lang::Ru, 10);
        assert_eq!(ws(&s), 0);
        let mut ask = ev("PermissionRequest", "a");
        ask["tool_name"] = json!("Bash");
        ask["tool_input"] = json!({"command": "ls"});
        let r = req(20, ask.clone());
        s.apply(&r, Lang::Ru, 20);
        assert_eq!(ws(&s), 20);
        assert_eq!(s.map["a"].since, 10);
        let (tx, _rx) = channel();
        let id = s.ask(&r, tx, Lang::Ru, 20, |_| false).unwrap();
        // Повторная просьба и повторное уведомление не сдвигают время ожидания.
        let mut note = ev("Notification", "a");
        note["notification_type"] = json!("permission_prompt");
        s.apply(&req(30, note), Lang::Ru, 30);
        let r2 = req(35, ask);
        s.apply(&r2, Lang::Ru, 35);
        assert_eq!(ws(&s), 20);
        // Пока просьба жива, Stop и новое слово человека не сбрасывают ожидание.
        let mut stop = ev("Stop", "a");
        stop["background_tasks"] = json!([{"type": "subagent"}]);
        s.asks[0].agent = Some("h".into());
        s.apply(&req(40, stop), Lang::Ru, 40);
        assert_eq!(ws(&s), 20);
        // Ответили — ожидание сброшено, since не тронут.
        assert!(s.take(&id).is_some());
        assert_eq!(ws(&s), 0);
        assert_eq!(state(&s, "a"), Some(State::Working));
        // Старое сохранение без нового поля читается без ошибки.
        let mut old = serde_json::to_value(&s.map["a"]).unwrap();
        old.as_object_mut().unwrap().remove("waiting_since");
        let parsed: Session = serde_json::from_value(old).unwrap();
        assert_eq!(parsed.waiting_since, 0);
    }
}
