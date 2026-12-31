/* Имитация программы по docs/CONTRACT.md. */
(function (root) {
	"use strict";
	var eventCb = null;
	var bandsTimer = 0;
	var bandsPhase = 0;
	var COVERS = [
		{ name: "night", colors: ["#060f4d", "#d719a8", "#581474"] },
		{ name: "white", colors: ["#ffffff", "#f4f4f6", "#e6e8ec"] },
		{ name: "black", colors: ["#050505", "#111114", "#1d1d22"] },
		{ name: "gray", colors: ["#80848c", "#a0a4ac", "#585c64"] },
		{ name: "bright-mix", colors: ["#ff3b30", "#ffcc00", "#00c7be"] },
		{ name: "neon-green", colors: ["#00ff87", "#0a6b3d", "#032614"] },
		{ name: "sun", colors: ["#ff9500", "#ff5e3a", "#ffd60a"] },
		{ name: "ocean", colors: ["#007aff", "#32ade6", "#05204a"] },
		{ name: "violet", colors: ["#af52de", "#5e5ce6", "#2a1654"] },
		{ name: "rose", colors: ["#ff2d55", "#ff8ab5", "#4c0a21"] },
		{ name: "mint", colors: ["#d1fae5", "#6ee7b7", "#065f46"] },
		{ name: "sand", colors: ["#f5e6d3", "#d4a373", "#6c4a2e"] },
	];
	function coverSvg(colors) {
		var c1 = colors[0] || "#111", c2 = colors[1] || "#444", c3 = colors[2] || "#222";
		var svg = '<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128">'
			+ '<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1">'
			+ '<stop offset="0%" stop-color="' + c1 + '"/>'
			+ '<stop offset="55%" stop-color="' + c2 + '"/>'
			+ '<stop offset="100%" stop-color="' + c3 + '"/>'
			+ '</linearGradient></defs><rect width="128" height="128" fill="url(#g)"/>'
			+ '<circle cx="88" cy="40" r="28" fill="rgba(255,255,255,0.16)"/></svg>';
		return "data:image/svg+xml;utf8," + encodeURIComponent(svg);
	}
	var now = Date.now();
	var state = {
		media: { players: [ { id: "Spotify.exe", app: "Spotify", title: "Night City", artist: "Demo Artist", cover: "assets/cover.jpg",
					colors: COVERS[0].colors, playing: true, position: 125000, at: now, duration: 213000, canSeek: true, canNext: true, canPrev: true, volume: 0.65 }, { id: "chrome.exe", app: "YouTube Music", title: "Signal Flow", artist: "K. Lindner", cover: coverSvg(COVERS[7].colors), colors: COVERS[7].colors,
					playing: false, position: 42000, at: now, duration: 184000, canSeek: true, canNext: true, canPrev: true, volume: 0.5 },
			], active: "Spotify.exe" },
		agents: [ { id: "sess-voxly", project: "Voxly", title: "Ускорить распознавание и убрать паузы", state: "waiting",
				action: "Ждёт разрешения: npm run build", since: now - 12 * 60000, waiting_since: now - 12 * 60000, steps: [{ text: "Читает flow.rs", at: now - 13 * 60000 }], subagents: 1,
				 lastMessage: "Собрал релизную конфигурацию, осталось проверить запуск.", }, { id: "sess-jarvis", project: "Website", title: "Сводка открытых задач за день", state: "working",
				action: "Читает заметки проекта", since: now - 4 * 60000, waiting_since: 0, steps: [], subagents: 0, lastMessage: "", plan: { done: 2, total: 5, now: "Собрать сводку" }, }, { id: "sess-maestro", project: "Maestro", title: "Собрать интерфейс острова", state: "done", action: "Готово",
				since: now - 25 * 60000, steps: [], subagents: 2, lastMessage: "Все 12 проверок интерфейса прошли без ошибок.", },
		],
		ask: [],
		limits: { fiveHour: { used: 38, resetsAt: now + 2 * 3600000 }, week: { used: 19, resetsAt: now + 4 * 86400000 }, at: now },
		modes: { list: [ { id: "self", name: "Самоулучшение", icon: "spark", about: "Находит, что мешало за последние дни, и сразу исправляет", color: "#7c9cff", access: "edit", minutes: 15, lastRun: now - 86400000 },
				{ id: "review", name: "Ревизия проекта", icon: "loupe", about: "Смотрит проект глазами нового человека и говорит, что починить", color: "#53d18c", access: "read", minutes: 15, lastRun: 0, pick: true },
				{ id: "useful", name: "Что полезного сделать", icon: "compass", about: "Сам выбирает самое полезное дело и доводит до готового", color: "#ffb45c", access: "read", minutes: 10, lastRun: now - 5 * 86400000 },
			], run: null, history: [] },
		board: [
			{ id: "b1", title: "Voxly 0.8: скорость и имена", state: "ready", line: "Прочитай целиком и выполни C:\\tasks\\voxly.md", level: "High", report: "", at: now - 3600000 },
			{ id: "b2", title: "Maestro 2.3: интерфейс", state: "review", line: "Прочитай целиком и выполни C:\\tasks\\ui.md", level: "Medium", report: "C:\\reports\\ui.md", at: now - 1200000 },
		],
		shelf: [ { id: "s1", path: "C:\\Pictures\\ref.png", name: "ref.png", kind: "image", size: 248100, thumb: "assets/cover.jpg" },
			{ id: "s2", path: "C:\\Documents\\notes.md", name: "notes.md", kind: "file", size: 4200, thumb: "" },
		],
		settings: { language: "ru", skin: "black", screen: "main", autostart: true, hideFullscreen: true, quietFrom: "23:00", quietTo: "08:00", hotkeyToggle: "Ctrl+Alt+N",
			hotkeyAllow: "Ctrl+Alt+Y", hotkeyDeny: "Ctrl+Alt+D", sounds: true, music: true, agents: true, modesDir: "C:\\Documents\\Maestro\\modes",
			boardDir: "C:\\Documents\\Maestro\\board", shelf: true, hud: true, levels: "maestro", reducedMotion: "system", claudeConnected: true, openChat: true, hideInFront: true, modes: true },
		update: { state: "none", version: "0.3.0", progress: 0 },
	};
	function send(ev) {
		if (eventCb) eventCb(ev);
	}
	function sendModes() {
		send(JSON.parse(JSON.stringify({ type: "modes", list: state.modes.list, run: state.modes.run, history: state.modes.history })));
	}
	/** Режим «работает»: шаги, правки и итог, как у настоящего. */
	var DEMO_STEPS = ["Читает Открытые нити.md", "Нашёл две повторные жалобы на одно и то же, сверяю с правилами.", "Ищет «монитор мигает»", "Правит Ошибки и уроки.md", "Запускает find.js «монитор мигает»"];
	function demoRun(m, task) {
		if (state.modes.run) state.modes.history.unshift(state.modes.run);
		state.modes.run = { id: "r" + Date.now(), mode: m.id, name: m.name, task: task || "", state: "running", startedAt: Date.now(), finishedAt: 0, step: "Запускается", steps: [], session: "0", changes: [], cards: [], undone: false, seen: false };
		return state.modes.run;
	}
	function demoVerdict(run) {
		run.state = "done";
		run.finishedAt = Date.now();
		run.step = "";
		run.report = "C:\\reports\\self.md";
		run.verdict = { title: "Поиск теперь находит ответ про мигающий монитор с первого раза", done: ["Добавил заметке слова, которыми ты об этом спрашиваешь", "Записал правило: сначала смотреть журнал сбоев, потом чинить", "Убрал две устаревшие строки из списка дел"], check: "задал поиску 5 твоих вопросов: было 3 верных ответа, стало 5", left: "голос Jarvis Welcome ждёт твоего выбора" };
		run.changes = [ { path: "C:\\vault\\Ошибки и уроки.md", name: "Ошибки и уроки.md", created: false, added: 2, removed: 0 }, { path: "C:\\vault\\Мигание монитора.md", name: "Мигание монитора.md", created: false, added: 1, removed: 1 }, { path: "C:\\vault\\Проверка поиска.md", name: "Проверка поиска.md", created: true, added: 14, removed: 0 } ];
		run.cards = [ { id: "1", title: "Проверка приложений перед словом «готово»", why: "28 декабря ты дважды получил сырое приложение", plan: "Короткий список проверок", state: "new" }, { id: "2", title: "Замерить скорость голосовых команд", why: "Три жалобы за неделю", plan: "20 команд поверх громкого видео", state: "new" } ];
	}
	/** Выдуманный рабочий день: чтобы итог дня и неделя были видны и без программы. */
	(function seedDay() {
		if (localStorage.maestroLog) return;
		var log = [], days = {}, d = new Date(), names = ["Voxly", "Website", "Maestro", "Voxly", "Maestro"], ids = ["sess-voxly", "sess-jarvis", "sess-maestro"];
		var start = new Date(); start.setHours(0, 5, 0, 0);
		for (var i = 0, at = Math.max(+start, now - 9.4 * 3600000); at < now - 600000; i++) {
			var took = (4 + (i * 7) % 23) * 60000;
			at += took + ((i * 5) % 4 ? 6 : 38) * 60000;
			if (at < now) log.push([at, took, ids[i % 3], names[i % 5]]);
		}
		for (var n = 6; n >= 0; n--) {
			var x = new Date(d); x.setDate(d.getDate() - n);
			var k = [x.getFullYear(), x.getMonth() + 1, x.getDate()].map(function (v) { return String(v).padStart(2, "0"); }).join("-");
			days[k] = n ? [[9, 14, 6, 17, 3, 12][6 - n], 7200000] : [log.length, log.reduce(function (m, r) { return m + r[1]; }, 0)];
		}
		localStorage.maestroLog = JSON.stringify(log);
		localStorage.maestroDays = JSON.stringify(days);
	})();
	function sendAll() {
		send({ type: "settings", value: JSON.parse(JSON.stringify(state.settings)) });
		send({ type: "media", players: state.media.players, active: state.media.active });
		send({ type: "agents", list: state.agents });
		send({ type: "ask", list: state.ask });
		send({ type: "limits", fiveHour: state.limits.fiveHour, week: state.limits.week, at: Date.now() });
		sendModes();
		send({ type: "board", list: state.board });
		send({ type: "shelf", list: state.shelf });
		send({ type: "update", state: state.update.state, version: state.update.version, progress: state.update.progress });
		send({ type: "window", state: "shown", scale: 1.25, screen: { w: 1536, h: 864 } });
	}
	function setBandsOn(on) {
		if (on && !bandsTimer) { bandsTimer = setInterval(function () { var active = state.media.players.find(function (p) { return p.id === state.media.active; });
				var v = new Array(24);
				bandsPhase += 0.19;
				for (var i = 0; i < 24; i++) { if (!active || !active.playing) { v[i] = 0; continue; }
					var bass = i < 8 ? 0.55 + 0.4 * Math.abs(Math.sin(bandsPhase * 1.1 + i * 0.25)) : 0;
					var mid = i >= 8 && i < 16 ? 0.35 + 0.35 * Math.abs(Math.sin(bandsPhase * 0.8 + i * 0.4)) : 0;
					var hi = i >= 16 ? 0.2 + 0.25 * Math.abs(Math.cos(bandsPhase * 1.6 + i * 0.5)) : 0;
					v[i] = Math.min(1, bass + mid + hi);
				}
				send({ type: "bands", v: v }); }, 66);
		} else if (!on && bandsTimer) { clearInterval(bandsTimer);
			bandsTimer = 0;
		}
	}
	function findPlayer(id) {
		for (var i = 0; i < state.media.players.length; i++) { if (state.media.players[i].id === id) return state.media.players[i];
		}
		return state.media.players[0] || null;
	}
	function handle(name, args) {
		args = args || {};
		var p;
		switch (name) {
			case "ready":
				sendAll();
				return { ok: true };
			case "shape":
			case "mode":
				return { ok: true };
			case "bands":
				setBandsOn(!!args.on);
				return { ok: true };
			case "media.toggle":
				p = findPlayer(args.id);
				if (p) { var elapsed = p.playing ? (Date.now() - p.at) : 0;
					p.position = Math.min(p.duration, p.position + elapsed);
					p.at = Date.now();
					p.playing = !p.playing;
					send({ type: "media", players: state.media.players, active: state.media.active });
				}
				return { ok: true };
			case "media.next":
			case "media.prev":
				p = findPlayer(args.id);
				if (p) { p.position = 0;
					p.at = Date.now();
					send({ type: "media", players: state.media.players, active: state.media.active });
				}
				return { ok: true };
			case "media.seek":
				p = findPlayer(args.id);
				if (p) { p.position = Math.max(0, Math.min(p.duration, Number(args.position) || 0));
					p.at = Date.now();
					send({ type: "media", players: state.media.players, active: state.media.active });
				}
				return { ok: true };
			case "media.volume":
				p = findPlayer(args.id);
				if (p) { p.volume = Math.max(0, Math.min(1, Number(args.volume) || 0));
					send({ type: "media", players: state.media.players, active: state.media.active });
				}
				return { ok: true };
			case "media.select":
				if (args.id) { state.media.active = args.id;
					send({ type: "media", players: state.media.players, active: state.media.active });
				}
				return { ok: true };
			case "agent.say":
				state.agents.forEach(function (a) { if (a.id === args.session) a.words = (a.words || 0) + 1; });
				send({ type: "agents", list: state.agents });
				return { ok: true };
			case "openStudio":
			case "shelf.copy":
			case "shelf.open":
				return { ok: true };
			case "shelf.clear":
				state.shelf = [];
				send({ type: "shelf", list: state.shelf });
				return { ok: true };
			case "shelf.make":
				state.shelf = state.shelf.concat([{ id: "m" + Date.now(), path: "C:\\Pictures\\ref." + args.what, name: "ref." + (args.what === "small" ? "jpg" : args.what), kind: args.what === "pdf" || args.what === "zip" ? "file" : "image", size: 91200, thumb: "" }]);
				send({ type: "shelf", list: state.shelf });
				return { ok: true, names: ["ref." + (args.what === "small" ? "jpg" : args.what)] };
			case "agent.focus":
			case "agent.folder":
				return { ok: true };
			case "agent.hide":
				state.agents = state.agents.filter(function (a) { return a.id !== args.session; });
				send({ type: "agents", list: state.agents });
				return { ok: true };
			case "ask.answer":
			case "ask.reply":
			case "ask.pass":
				state.ask = state.ask.filter(function (q) { return q.id !== args.id; });
				send({ type: "ask", list: state.ask });
				return { ok: true };
			case "mode.run":
				var m = state.modes.list.find(function (x) { return x.id === args.id; });
				if (m) demoRun(m);
				sendModes();
				return { ok: true };
			case "mode.folders":
				return { ok: true, list: [ { name: "Voxly", path: "C:\\Projects\\Voxly" }, { name: "Maestro", path: "C:\\Projects\\Maestro" }, { name: "shainykowfo.github.io", path: "C:\\Projects\\shainykowfo.github.io" } ] };
			case "mode.stop":
				if (state.modes.run) { state.modes.run.state = "stopped"; state.modes.run.finishedAt = Date.now(); }
				sendModes();
				return { ok: true };
			case "card.set":
				var card = state.modes.run && state.modes.run.cards.find(function (c) { return c.id === args.card; });
				if (card && args.state === "doing") demoRun(state.modes.list.find(function (x) { return x.id === state.modes.run.mode; }), card.title);
				else if (card) card.state = args.state;
				sendModes();
				return { ok: true };
			case "run.undo":
				if (state.modes.run) state.modes.run.undone = true;
				sendModes();
				return { ok: true };
			case "run.seen":
				if (state.modes.run) state.modes.run.seen = true;
				return { ok: true };
			case "system":
				return { ok: true, cpu: 23, mem: 61 };
			case "levels.ready":
			case "awake.set":
			case "modes.examples":
			case "note.add":
				return { ok: true };
			case "run.chat":
			case "run.open":
			case "run.file":
				return { ok: true };
			case "board.copy":
			case "board.open":
				return { ok: true };
			case "shelf.add":
				if (Array.isArray(args.paths)) { args.paths.forEach(function (fp, i) { var nm = String(fp).split(/[\\/]/).pop() || fp;
						state.shelf.unshift({ id: "s" + Date.now() + i, path: fp, name: nm, kind: /\.(png|jpg|webp|jpeg)$/i.test(nm) ? "image" : "file", size: 12345, thumb: "" }); });
					send({ type: "shelf", list: state.shelf });
				}
				return { ok: true };
			case "shelf.remove":
				state.shelf = state.shelf.filter(function (s) { return s.id !== args.id; });
				send({ type: "shelf", list: state.shelf });
				return { ok: true };
			case "shelf.dragOut":
			case "shelf.copyPath":
				return { ok: true };
			case "claude.preview":
				return { ok: true, preview: JSON.stringify({ hooks: { PreToolUse: [{ command: "maestro-hook.exe pre-tool" }],
							PostToolUse: [{ command: "maestro-hook.exe post-tool" }], Notification: [{ command: "maestro-hook.exe notify" }] }, }, null, 2),
				};
			case "claude.connect":
				state.settings.claudeConnected = true;
				send({ type: "settings", value: state.settings });
				return { ok: true };
			case "claude.disconnect":
				state.settings.claudeConnected = false;
				send({ type: "settings", value: state.settings });
				return { ok: true };
			case "settings.set":
				if (args.key) { state.settings[args.key] = args.value;
					send({ type: "settings", value: JSON.parse(JSON.stringify(state.settings)) });
				}
				return { ok: true };
			case "openSettings":
				return { ok: true, opened: args.section || "general" };
			case "update.check":
				state.update = { state: "available", version: "0.3.0", progress: 0 };
				send({ type: "update", state: state.update.state, version: state.update.version, progress: state.update.progress });
				return { ok: true };
			case "update.install":
				state.update = { state: "ready", version: "0.3.0", progress: 1 };
				send({ type: "update", state: state.update.state, version: state.update.version, progress: state.update.progress });
				return { ok: true };
			case "quit":
				return { ok: true };
			default:
				return { ok: false, error: "Unknown command: " + name };
		}
	}
	root.MaestroMock = {
		onEvent: function (cb) { eventCb = cb; },
		handle: handle,
		emit: send,
		demoSteps: function (n) {
			var run = state.modes.run;
			run.steps = DEMO_STEPS.slice(0, n).map(function (x, i) { return { text: x, at: run.startedAt + (i + 1) * 9000 }; });
			run.step = DEMO_STEPS[n - 1];
			if (n > 3) run.changes = [ { path: "C:\\vault\\Ошибки и уроки.md", name: "Ошибки и уроки.md", created: false, added: 2, removed: 0 } ];
			sendModes();
		},
		demoDone: function () { demoVerdict(state.modes.run); sendModes(); },
		state: state,
		covers: COVERS,
		coverSvg: coverSvg,
	};
})(typeof window !== "undefined" ? window : globalThis);
