/* Maestro — главный контроллер острова. */
(function () {
	"use strict";
	const B = window.MaestroBridge, I = window.MaestroI18n, P = window.MaestroPriority;
	const C = window.MaestroColor, M = window.MaestroMotion, H = window.MaestroPeople, O = window.MaestroOffice, S = window.MaestroStats;
	const $ = (s, r) => (r || document).querySelector(s);
	const $$ = (s, r) => Array.from((r || document).querySelectorAll(s));
	const island = $("#island"), islandBg = $("#islandBg"), islandPath = $("#islandPath"), islandShade = $("#islandShade"), fly = $("#flyCover");
	const icon = (name, cls) => `<svg${cls ? ` class="${cls}"` : ""} aria-hidden="true"><use href="#i-${name}"/></svg>`;
	const node = (tag, cls, text) => {
		const el = document.createElement(tag);
		if (tag === "button") el.type = "button";
		if (cls) el.className = cls;
		if (text !== undefined) el.textContent = text;
		return el;
	};
	const button = (cls, text, onClick) => {
		const b = node("button", cls, text);
		b.addEventListener("click", (e) => { e.stopPropagation(); onClick(e, b); });
		return b;
	};
	const iconButton = (name, label, onClick) => {
		const b = button("icon-btn small", undefined, onClick);
		b.innerHTML = icon(name);
		b.setAttribute("aria-label", label);
		b.title = label;
		return b;
	};
	const badge = (name, cls, tint) => {
		const b = node("span", "badge " + (cls || ""));
		b.innerHTML = icon(name);
		if (tint) b.style.setProperty("--tint", tint);
		return b;
	};
	const names = (title, sub, big) => {
		const n = node("div", "names");
		n.append(node("div", (big ? "t-lg" : "t-md") + " ellipsis", title));
		if (sub) n.append(node("div", "t-sm ellipsis", sub));
		return n;
	};
	const line = (name, text, cls) => {
		const l = node("div", "line " + (cls || ""));
		l.innerHTML = icon(name);
		l.append(node("span", "", text));
		return l;
	};

	const TABS = ["home", "modes", "board", "shelf", "tools"];
	/** Значки режимов: имена из шапки файла режима. */
	const MODE_ICON = {
		spark: '<path d="M12 3.5c.6 4.9 3.1 7.4 8 8-4.9.6-7.4 3.1-8 8-.6-4.9-3.1-7.4-8-8 4.9-.6 7.4-3.1 8-8z"/>',
		loupe: '<circle cx="10.5" cy="10.5" r="6"/><path d="m15 15 5 5"/>',
		eye: '<path d="M2.5 12S6 5.8 12 5.8 21.5 12 21.5 12 18 18.2 12 18.2 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="2.6"/>',
		compass: '<circle cx="12" cy="12" r="8.5"/><path d="m15.5 8.5-2 5-5 2 2-5z"/>',
		bulb: '<path d="M12 3.5a6 6 0 0 0-3.6 10.8c.7.6 1.1 1.3 1.1 2.2h5c0-.9.4-1.6 1.1-2.2A6 6 0 0 0 12 3.5zM10 20h4"/>',
		wrench: '<path d="M14.7 6.3a4 4 0 0 0-5.4 5.4L4 17l3 3 5.3-5.3a4 4 0 0 0 5.4-5.4l-2.3 2.3-2.4-.6-.6-2.4z"/>',
		moon: '<path d="M19.5 14.5A7.5 7.5 0 0 1 9.5 4.5a7.8 7.8 0 1 0 10 10z"/>',
		folder: '<path d="M3.5 7.5a2 2 0 0 1 2-2h3.7l2 2h7.3a2 2 0 0 1 2 2v7.5a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"/>',
	};
	const modeBadge = (m, cls) => {
		const b = node("span", "badge " + (cls || ""));
		b.style.setProperty("--tint", (m && m.color) || "#7c9cff");
		b.innerHTML = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${MODE_ICON[m && m.icon] || MODE_ICON.spark}</svg>`;
		return b;
	};

	const store = {
		media: { players: [], active: null }, agents: [], asks: [], limits: null,
		modes: { list: [], run: null, history: [] }, board: [], shelf: [],
		hud: null, hudUntil: 0, ready: null, readyUntil: 0, verdictUntil: 0, timerEnd: 0, watchStart: 0,
		error: null, errorDismissed: false, errorAgentDismissed: false,
		update: { state: "none", version: "", progress: 0 }, updateOverlay: false, onboardingOverlay: false,
		window: { state: "shown", scale: 1, screen: { w: 1536, h: 864 } },
		settings: { language: "ru", skin: "black", reducedMotion: "system", music: true, agents: true, shelf: true, hud: true },
	};
	const ui = {
		mode: "auto",            // "auto" | "hover" | "open"
		tab: "home", state: "idle", idleKind: "empty", hoverKind: "clock",
		pick: null, showHistory: false,
		qAskId: null, qIdx: 0, qAnswers: {}, qSelected: {},
		clock: "timer", minutes: 25, watchKept: 0, picked: new Set(), giving: null, sayTo: null, dropping: false,
		pointingInside: false, timers: {}, bandsOn: false,
		lastShapeKey: "", lastFocus: false, askFocus: false, lastPaletteKey: "", startedAt: {}, heardAt: 0,
	};
	const lang = () => I.getLang(store.settings.language);
	const t = (k, v) => I.t(lang(), k, v);
	/** Один таймер на имя: новый заменяет прежний. */
	const later = (name, ms, fn) => {
		clearTimeout(ui.timers[name]);
		ui.timers[name] = setTimeout(() => { ui.timers[name] = 0; fn(); }, ms);
	};
	const cancel = (name) => { clearTimeout(ui.timers[name]); ui.timers[name] = 0; };
	function cmd(name, args) {
		return B.invoke(name, args).then((r) => {
			if (r && r.ok === false) onEvent({ type: "error", text: r.error || t("error") });
			return r;
		});
	}

	/* ---------- форма острова ---------- */
	let curW = 96, curH = 7, curR = 18;
	function sendShape(w, h, r) {
		const key = [w, h, r].map(Math.round).join("x");
		if (key === ui.lastShapeKey) return;
		ui.lastShapeKey = key;
		// по этой форме программа решает, где остров ловит мышь, а где клики проходят насквозь
		B.invoke("shape", { w: Math.round(w), h: Math.round(h), r: Math.round(r) });
	}
	/** Тело и уголки у края экрана одним контуром: между отдельными кусками оставалась светлая щель. */
	function islandPathD(x, w, h, r, e) {
		r = Math.max(0, Math.min(r, w / 2, h - Math.min(e, h)));
		e = Math.max(0, Math.min(e, h));
		const R = x + w, arc = (q, out, tx, ty) => q ? `A${q} ${q} 0 0 ${out} ${tx} ${ty}` : `L${tx} ${ty}`;
		// выше экрана контур продолжается: иначе сглаживание осветляет самый верхний ряд точек
		return `M${x - e} -6V0${arc(e, 1, x, e)}V${h - r}${arc(r, 0, x + r, h)}H${R - r}${arc(r, 0, R, h - r)}V${e}${arc(e, 1, R + e, 0)}V-6Z`;
	}
	/** Края ставим точно на пиксели экрана: слева и справа поровну, при любом масштабе. */
	function snap(winW, w, h, dpr) {
		const all = Math.round(winW * dpr), px = Math.round(w * dpr), wide = px + (px + all) % 2;
		return { x: (all - wide) / 2 / dpr, w: wide / dpr, h: Math.round(Math.max(4, h) * dpr) / dpr };
	}
	const inTauri = () => document.documentElement.classList.contains("in-tauri");
	function applyShape() {
		if (!inTauri()) {
			island.style.width = curW.toFixed(1) + "px";
			island.style.height = Math.max(4, curH).toFixed(1) + "px";
			return;
		}
		const p = snap(window.innerWidth, curW, curH, window.devicePixelRatio || 1);
		const bare = island.dataset.skin === "cover", strip = island.dataset.state === "idle" && island.dataset.idle === "empty";
		const r = Math.max(4, Math.min(curR, p.h - 4));
		island.style.left = p.x + "px";
		island.style.width = p.w + "px";
		island.style.height = p.h + "px";
		island.style.borderRadius = `0 0 ${r}px ${r}px`;
		islandBg.classList.toggle("off", bare);
		islandBg.classList.toggle("flat", strip);
		if (bare) return;
		const d = islandPathD(p.x, p.w, p.h, r, strip ? 0 : 10);
		islandPath.setAttribute("d", d);
		islandShade.setAttribute("d", d);
	}
	window.addEventListener("resize", () => applyShape());
	if (window.matchMedia) {
		const watchDpr = () => {
			const mq = window.matchMedia(`(resolution: ${window.devicePixelRatio || 1}dppx)`);
			const onChange = () => { applyShape(); watchDpr(); };
			if (mq.addEventListener) mq.addEventListener("change", onChange, { once: true });
		};
		watchDpr();
	}
	const rSpring = new M.Spring({ from: curR, stiffness: 360, damping: 34, mass: 1, onUpdate: (v) => { curR = v; applyShape(); } });
	const wSpring = new M.Spring({ from: curW, stiffness: 360, damping: 30, mass: 1, onUpdate: (v) => { curW = v; applyShape(); } });
	const hSpring = new M.Spring({ from: curH, stiffness: 360, damping: 30, mass: 1, onUpdate: (v) => { curH = v; applyShape(); } });
	function measure(sel, min, max) {
		const el = $(sel), prev = el.style.height;
		el.style.height = "auto";
		const h = el.scrollHeight;
		el.style.height = prev;
		return Math.max(min, Math.min(max, Math.ceil(h)));
	}
	const RADIUS = { idle: 18, ready: 19, work: 19, hud: 19, open: 32 };
	const IDLE_W = { empty: 96, timer: 112, result: 176, music: 176 };
	/** Высота раскрытого острова — по содержимому: пустой черноты под коротким списком нет. */
	function openHeight() {
		if (ui.tab === "home") return 434;
		if (ui.tab === "tools") return 384;
		if (ui.tab === "board") return store.board.length ? Math.max(170, Math.min(434, 60 + store.board.length * 64)) : 250;
		if (ui.tab === "shelf") return store.shelf.length ? Math.min(434, 106 + Math.ceil(store.shelf.length / 5) * 136 + (ui.giving ? 52 : 0)) : 262;
		return store.modes.run && !running() ? 434 : store.modes.run || ui.showHistory || ui.pick ? 372 : store.modes.list.length ? 372 : 262;
	}
	function targetSize(st, onlyWidth) {
		const max = Math.min(680, (store.window.screen.w || 720) - 32);
		const tall = (w, sel, min, top) => [Math.min(w, max), onlyWidth ? 0 : measure(sel, min, top)];
		const size = bareSize(st, onlyWidth, max, tall), n = store.window.notch;
		if (!n) return size;
		// вырез камеры на MacBook: в покое содержимое стоит по бокам от него, в остальных видах — под ним
		if (st === "idle") return ui.idleKind === "empty" ? [n.w, n.h] : [n.w + Math.max(120, size[0] * 1.25), Math.max(size[1], n.h)];
		return [Math.max(size[0], n.w + 40), size[1] + n.h];
	}
	function bareSize(st, onlyWidth, max, tall) {
		switch (st) {
			case "idle": return [ui.idleKind === "both" ? 144 + 30 * ui.crewN + (ui.crewWaits ? 54 : ui.ticks ? 62 : 0) : ui.idleKind === "agents" ? (ui.crewWaits ? 158 : 114 + (ui.ticks ? 18 : ui.longRun ? 14 : 0)) + 34 * ui.crewN : (IDLE_W[ui.idleKind] || 188) + (ui.ticks ? 62 : 0), ui.idleKind === "empty" ? 7 : 36];
			case "hover": return ui.hoverKind === "player" ? [440, 124] : ui.hoverKind === "agents" ? [Math.min(500, max), 178] : tall(420, "#viewHover", 64, 190);
			case "hud": return [store.hud && store.hud.kind === "charger" ? 350 : 300, 38];
			case "ready": return store.ready && store.ready.agent ? tall(490, "#viewReady", 84, 150) : [Math.min(ui.readyW || 380, max), 38];
			case "work": return [Math.min(420, max), 38];
			case "permission": return tall(480, "#viewPermission", 112, 260);
			case "question": return tall(500, "#viewQuestion", 160, 400);
			case "verdict": return tall(480, "#viewVerdict", 112, 330);
			case "error": return tall(460, "#viewError", 54, 130);
			case "update": return tall(420, "#viewUpdate", 54, 130);
			case "onboarding": return tall(500, "#viewOnboarding", 84, 150);
			default: return [Math.min(700, max + 20), openHeight()];
		}
	}
	function clipWords(view) {
		$$(".ellipsis", view).forEach((el) => {
			if (el.children.length || el.closest(".tag") || !el.clientWidth || el.scrollWidth <= el.clientWidth + 1) return;
			const full = el.textContent, words = full.split(" ");
			el.title = full;
			while (words.length > 1) {
				words.pop();
				el.textContent = words.join(" ") + "…";
				if (el.scrollWidth <= el.clientWidth + 1) return;
			}
			el.textContent = full;
		});
	}
	function syncShape() {
		const view = $(".view-" + ui.state);
		view.style.width = targetSize(ui.state, true)[0] + "px";
		const [w, h] = targetSize(ui.state);
		view.style.height = (ui.state === "idle" ? h : h - notchH()) + "px";
		later("clip", 200, () => clipWords(view));
		// у полоски в покое зона пошире, чтобы попадать с размаху
		const strip = ui.state === "idle" && ui.idleKind === "empty";
		const r = strip ? 0 : island.classList.contains("tall-ready") ? 26 : RADIUS[ui.state] || 28;
		sendShape(strip ? Math.max(170, w) : w, h, r);
		rSpring.to(r);
		wSpring.to(w);
		hSpring.to(h);
		applyShape();
		flyTo(w);
	}
	/** Обложка одна на все виды: она не пропадает, а едет на своё место вместе с островом. */
	const BASE = 104, at = { x: 0, y: 7, s: 22, r: 6 };
	function placeCover() {
		fly.style.transform = `translate(${at.x.toFixed(2)}px, ${at.y.toFixed(2)}px) scale(${(at.s / BASE).toFixed(4)})`;
		fly.style.borderRadius = (at.r * BASE / Math.max(1, at.s)).toFixed(1) + "px";
	}
	const flySprings = ["x", "y", "s", "r"].map((k) => new M.Spring({ from: at[k], stiffness: 360, damping: 30, mass: 1, onUpdate: (v) => { at[k] = v; placeCover(); } }));
	const notchH = () => (store.window.notch ? store.window.notch.h : 0);
	function slot(w) {
		const s = bareSlot(w);
		if (s && ui.state !== "idle") s[1] += notchH();
		return s;
	}
	function bareSlot(w) {
		if (!fly.getAttribute("src")) return null;
		if (ui.state === "idle") return ui.idleKind === "music" || ui.idleKind === "both" ? [-w / 2 + 9, 7, 22, 6] : null;
		if (ui.state === "hover") return ui.hoverKind === "player" ? [-w / 2 + 14, 14, 96, 14] : null;
		if (ui.state !== "open" || ui.tab !== "home" || !activeTrack()) return null;
		const a = $("#openArt"), v = $("#viewOpen");
		let x = 0, y = 0;
		for (let el = a; el && el !== v; el = el.offsetParent) { x += el.offsetLeft; y += el.offsetTop; }
		return [x - w / 2, y, a.offsetWidth, 12];
	}
	function flyTo(w) {
		const to = slot(w), hidden = !fly.classList.contains("on");
		fly.classList.toggle("on", !!to);
		if (to) flySprings.forEach((sp, i) => (hidden ? sp.jumpTo(to[i]) : sp.to(to[i])));
	}

	/* ---------- настройки и подписи ---------- */
	function applyPalette(colors) {
		const key = (Array.isArray(colors) ? colors.join() : "") + store.settings.skin;
		if (key === ui.lastPaletteKey) return;
		ui.lastPaletteKey = key;
		const pal = C.coverPalette(colors);
		["c1", "c2", "c3"].forEach((k) => island.style.setProperty("--" + k, pal[k]));
		island.style.setProperty("--accent", Array.isArray(colors) && store.settings.skin !== "cover" ? pal.accent : "#fff");
	}
	function applySettings() {
		const s = store.settings;
		island.dataset.skin = s.skin === "cover" ? "cover" : "black";
		M.setReducedMode(s.reducedMotion || "system");
		document.documentElement.classList.toggle("reduced-motion", M.isReduced());
		document.documentElement.lang = lang();
		updateStaticLabels();
		renderAll();
	}
	function updateStaticLabels() {
		["toolNote", "toolToday"].forEach((id) => { $("#" + id).textContent = t(id); });
		$("#awakeText").textContent = t("awake");
		$("#btnNote").textContent = t("noteSave");
		$("#note").placeholder = t("notePlaceholder");
		ui.timerShown = undefined;
		const text = { btnAlways: "always", btnAllow: "allow", btnDeny: "deny", btnPass: "pass", btnQSend: "send", btnQBack: "back", btnQPass: "pass",
			shelfDrop: "shelfDrop", noTrackSub: "noTrackSub" };
		for (const id in text) $("#" + id).textContent = t(text[id]);
		const label = (sel, key) => $$(sel).forEach((el) => { el.setAttribute("aria-label", t(key)); if (el.tagName === "BUTTON") el.title = t(key); });
		$$("#clockSeg button").forEach((b) => { b.textContent = t(b.dataset.clock === "timer" ? "clockTimer" : "clockWatch"); });
		label("#btnSettings", "settings");
		label("#btnExpand", "expand");
		label("#saySend", "say");
		label("#dial", "clockTimer");
		label("#btnErrDismiss", "dismiss");
		label("#btnUpdateDismiss", "dismiss");
		label("#btnTimer", "clockTimer");
		label("[data-ctl='prev']", "prev");
		label("[data-ctl='next']", "next");
		label(".js-play", "playPause");
		label(".seek", "seekLabel");
		label("#volBar", "volumeLabel");
		$("#qInput").placeholder = t("otherAnswerPlaceholder");
	}

	/* ---------- музыка ---------- */
	const activeTrack = () => (store.settings.music === false ? null : P.pickMedia(store.media));
	function trackPosMs(tr) {
		const base = Number(tr.position) || 0;
		if (!tr.playing) return base;
		return Math.min(Number(tr.duration) || base, base + Math.max(0, Date.now() - (Number(tr.at) || Date.now())));
	}
	function tickClock() {
		const now = new Date(), loc = lang() === "ru" ? "ru-RU" : "en-GB";
		const time = now.toLocaleTimeString(loc, { hour: "2-digit", minute: "2-digit" });
		$("#bigClock").textContent = time;
		$("#bigDate").textContent = now.toLocaleDateString(loc, { weekday: "long", day: "numeric", month: "long" });
		const tr = activeTrack(), known = !!(tr && tr.duration), pos = known ? trackPosMs(tr) : 0;
		$$(".js-seek-fill").forEach((el) => { el.style.width = known ? ((pos / tr.duration) * 100).toFixed(2) + "%" : "0%"; });
		$$(".js-time-cur").forEach((el) => { el.textContent = I.fmtTime(pos / 1000); });
		$$(".js-time-left").forEach((el) => { el.textContent = known ? "-" + I.fmtTime((tr.duration - pos) / 1000) : ""; });
	}
	/** Новая картинка ставится уже раскодированной: обложка не мигает пустотой. */
	function syncCover(src) {
		if (src && fly.getAttribute("src") !== src && fly.next !== src) {
			const pre = new Image(), put = () => {
				if (fly.next !== src) return;
				const first = !fly.getAttribute("src");
				fly.setAttribute("src", src);
				if (first) flyTo(targetSize(ui.state, true)[0]);
			};
			fly.next = pre.src = src;
			pre.decode().then(put, put);
		}
		if (!src) { fly.next = ""; fly.removeAttribute("src"); }
	}
	function renderPlayer() {
		const tr = activeTrack();
		island.classList.toggle("is-playing", !!(tr && tr.playing));
		applyPalette(tr && tr.colors);
		syncCover((tr && tr.cover) || "");
		$("#playerActive").hidden = !tr;
		$("#playerEmpty").hidden = !!tr;
		if (tr) {
			$("#hoverTitle").textContent = $("#openTitle").textContent = tr.title || t("noTrack");
			$("#hoverSub").textContent = $("#openSub").textContent = tr.artist || "";
			$$("[data-ctl='prev']").forEach((el) => { el.disabled = tr.canPrev === false; });
			$$("[data-ctl='next']").forEach((el) => { el.disabled = tr.canNext === false; });
			const many = store.media.players.length > 1, sw = $("#playerSwitch");
			sw.textContent = (tr.app || "") + (many ? "  ⇄" : "");
			sw.classList.toggle("many", many);
			sw.disabled = !many;
			const vol = typeof tr.volume === "number" ? tr.volume : -1;
			$("#volume").hidden = vol < 0;
			$("#volFill").style.width = Math.round(vol * 100) + "%";
			const n = P.countMeta(store);
			$("#hoverMeta").textContent = n.waitingCount ? "Claude " + t("waitShort") : n.workingCount ? t("workingN", { n: n.workingCount }) : "";
			$("#hoverMeta").classList.toggle("amber", n.waitingCount > 0);
		}
		tickClock();
	}
	/** Полосы из 24 частот. Между замерами их доводит сама видеокарта (transition), поэтому движение ровное. */
	function drawBars(v) {
		if (!v.some((x) => x > 0.01)) return;
		ui.heardAt = Date.now();
		island.classList.add("heard");
		$$(".bars.live").forEach((box) => Array.from(box.children).forEach((bar, i) => {
			const from = Math.floor((i * 20) / box.children.length) + 1, loud = (v[from] + v[from + 1] + v[from + 2]) / 3 || 0;
			// у каждой полосы свой потолок: иначе бас забирает всё, а остальные лежат точками
			const top = bar.top = Math.max(loud, (bar.top || 0.2) * 0.994, 0.08);
			bar.style.transform = "scaleY(" + (0.16 + 0.84 * Math.pow(loud / top, 1.3)).toFixed(2) + ")";
		}));
	}

	/* ---------- Claude ---------- */
	const STATE = { waiting: ["wait", 0], error: ["err", 1], working: ["claude", 2], done: ["ok", 3], idle: ["", 4] };
	const agents = () => (store.settings.agents === false ? [] : store.agents.slice().sort((a, b) => (STATE[a.state] || STATE.idle)[1] - (STATE[b.state] || STATE.idle)[1]));
	function agentText(a) {
		if (a.state === "working" || a.state === "waiting" || a.state === "error") return a.action || t(a.state);
		return a.lastMessage || t(a.state || "idle");
	}
	function focusAgent(a) {
		if (a.state === "waiting" && store.asks.length) setMode("auto");
		else cmd("agent.focus", { session: a.id });
	}
	const agentName = (a) => a.title || a.project || a.id;
	const poseOf = (a) => (a.state === "working" || a.state === "waiting" || a.state === "error" || a.state === "done" ? a.state : "idle");
	const personOf = (a, size) => H.person(a.id, poseOf(a), size);
	/** Кто спрашивает: тот же человечек, что и в списке. */
	const asker = (ask) => H.person(ask.session || ask.project, "waiting", 72);
	function agentRow(a, full) {
		const row = node(full ? "div" : "button", "agent-row is-" + (a.state === "waiting" ? "wait" : a.state));
		const body = full ? button("item-main", undefined, () => focusAgent(a)) : row;
		const text = names(agentName(a), [a.title && a.project, a.words ? t("wordsWait") : (a.subagents ? "+" + a.subagents + " · " : "") + agentText(a)].filter(Boolean).join(" · "));
		text.title = agentName(a);
		body.append(personOf(a, 38), text);
		if (full) {
			row.append(body);
			const acts = node("div", "item-acts");
			if (a.state === "working" || a.state === "waiting") acts.append(iconButton("chat", t("say"), () => openSay(a)));
			acts.append(iconButton("folder", t("openFolder"), () => cmd("agent.folder", { session: a.id })), iconButton("x", t("hideAgent"), () => cmd("agent.hide", { session: a.id })));
			if (a.plan && a.plan.total > 1 && a.state !== "done" && a.state !== "idle") row.append(planBar(a.plan));
			row.append(node("span", "time", I.fmtAgo(lang(), a.since)), acts);
		} else {
			row.append(node("span", "time", I.fmtAgo(lang(), a.since)));
			row.addEventListener("click", (e) => { e.stopPropagation(); focusAgent(a); });
		}
		return row;
	}
	/** План чата делениями: сколько сделано, где он сейчас. */
	function planBar(p) {
		const el = node("span", "plan"), n = Math.min(12, p.total), done = Math.round(p.done / p.total * n);
		for (let i = 0; i < n; i++) el.append(node("i", i < done ? "ok" : i === done ? "now" : ""));
		el.title = t("planOf", { d: p.done, n: p.total }) + (p.now ? " · " + p.now : "");
		return el;
	}
	/* ---------- написать работающему чату ---------- */
	function openSay(a) {
		ui.sayTo = a ? a.id : null;
		$("#say").hidden = !a;
		if (!a) return;
		$("#sayWho").replaceChildren(H.person(a.id, "working", 34));
		$("#sayText").value = "";
		$("#sayText").placeholder = t("sayTo", { n: agentName(a) });
		$("#sayText").focus();
	}
	function sendSay() {
		const text = $("#sayText").value.trim(), a = store.agents.find((g) => g.id === ui.sayTo);
		if (!text || !a) return;
		cmd("agent.say", { session: a.id, text }).then((r) => {
			if (!r || r.ok === false) return;
			$("#sayText").value = "";
			$("#sayText").placeholder = t("sayDone");
			later("say", 2600, () => openSay(null));
		});
	}
	/* ---------- студия: у каждого чата свой стол ---------- */
	const studios = [["#studio", "#studioTags", () => ui.state === "open" && ui.tab === "home"], ["#hoverStudio", "#hoverTags", () => ui.state === "hover" && ui.hoverKind === "agents"]].map(([host, tags, on]) => ({
		on, scene: O.mount($(host), $(tags), { who: (id) => store.agents.find((g) => g.id === id), name: agentName, about: (a) => agentName(a) + " · " + agentText(a), pick: focusAgent, tip: (a, ms) => t("catWaits", { t: I.fmtSpan(lang(), ms) }) }),
	}));
	function syncStudios() {
		const lim = store.limits || {}, used = (l) => (l && typeof l.used === "number" ? l.used : undefined), tr = activeTrack();
		studios.forEach(({ scene, on }) => {
			if (!on() || store.window.state === "hidden") { scene.stop(); return; }
			scene.still = M.isReduced();
			scene.set(agents().map((a) => ({ id: a.id, pose: poseOf(a), helpers: a.state === "working" ? a.subagents || 0 : 0, waitingSince: a.waiting_since || (a.state === "waiting" ? a.since || 0 : 0) })), { five: used(lim.fiveHour), week: used(lim.week), music: !!(tr && tr.playing) });
			scene.start();
		});
	}
	function emptyBlock(name, cls, title, sub, action) {
		const e = node("div", "empty");
		e.append(badge(name, "big " + cls), node("div", "t-md", title), node("div", "t-sm", sub));
		if (action) e.append(action);
		return e;
	}
	const connectButton = () => (store.settings.claudeConnected === false ? button("btn btn-solid", t("sClaudeConnect"), () => cmd("claude.connect", {})) : null);
	function renderClaude() {
		const list = agents(), all = $("#agentList"), lim = store.limits || {}, box = $("#limits");
		if (ui.sayTo && !list.some((a) => a.id === ui.sayTo && (a.state === "working" || a.state === "waiting"))) openSay(null);
		if (list.length) {
			// новый чат въезжает строкой, прежние стоят на месте
			const seen = ui.seenRows || new Set();
			all.replaceChildren(...list.map((a) => { const row = agentRow(a, true); if (ui.seenRows && !seen.has(a.id)) row.classList.add("fresh"); return row; }));
			ui.seenRows = new Set(list.map((a) => a.id));
		}
		else {
			const e = node("div", "empty");
			e.append(node("div", "t-md", t("noAgents")), node("div", "t-sm", t("noAgentsSub")), connectButton() || "");
			all.replaceChildren(e);
		}
		box.replaceChildren(...[["fiveHour", "lim5h", "limits5h"], ["week", "limWeek", "limitsWeek"]].filter(([k]) => lim[k] && typeof lim[k].used === "number").map(([k, short, long]) => {
			const l = lim[k], el = node("span", "ring " + (l.used >= 90 ? "err" : l.used >= 70 ? "wait" : ""));
			el.style.setProperty("--p", Math.min(100, l.used) * 3.6 + "deg");
			el.append(node("i"), node("span", "", t(short) + " " + Math.round(l.used) + "%"));
			el.title = t(long) + ": " + Math.round(l.used) + "%" + (l.resetsAt > Date.now() ? " · " + t("resetsIn", { t: I.fmtLeft(lang(), l.resetsAt) }) : "");
			return el;
		}));
		H.wake(() => M.isReduced() || store.window.state === "hidden");
		syncStudios();
	}

	/* ---------- режимы ---------- */
	const modeOf = (run) => store.modes.list.find((m) => m.id === run.mode) || { name: run.name || run.mode };
	const running = () => !!(store.modes.run && store.modes.run.state === "running");
	const runTitle = (run) => run.task || modeOf(run).name || run.name || run.mode;
	const duration = (run) => (run.finishedAt || run.state === "running" ? I.fmtTime(((run.finishedAt || Date.now()) - run.startedAt) / 1000) : "");
	function runMode(m, folder) {
		if (running()) { openTab("modes"); return; }
		if (m.pick && !folder) {
			B.invoke("mode.folders", {}).then((r) => { ui.pick = { mode: m, list: (r && r.list) || [] }; openTab("modes"); });
			return;
		}
		ui.pick = null;
		ui.showHistory = false;
		cmd("mode.run", folder ? { id: m.id, folder } : { id: m.id });
		openTab("modes");
	}
	function renderModes() {
		const list = store.modes.list, run = store.modes.run, on = running();
		$("#modeChips").replaceChildren(...list.map((m) => {
			const b = button("mode-chip" + (run && run.mode === m.id ? " on" : ""), undefined, () => runMode(m));
			b.dataset.mode = m.id;
			b.style.setProperty("--tint", m.color);
			b.disabled = on;
			b.append(modeBadge(m), node("span", "", m.name || m.id));
			return b;
		}));
		renderRun();
	}
	function verdictTitle(run) {
		if (run.verdict && run.verdict.title) return run.verdict.title;
		if (run.state === "failed") return run.error || t("runFailed");
		return t(run.state === "stopped" ? "runStopped" : "runNoVerdict");
	}
	/** Что режим сделал на самом деле: слова модели плюс файлы, которые Maestro видел сам. */
	function verdictLines(run, short) {
		const v = run.verdict || {}, out = [];
		(v.done || []).slice(0, short ? 3 : 6).forEach((d) => out.push(line("check", d, "ok")));
		if (run.error && run.verdict) out.push(line("alert", run.error, "err"));
		if (short) return out;
		if (v.check) out.push(line("shield", t("checked") + " " + v.check, "quiet"));
		if (v.left) out.push(line("clock", t("left") + " " + v.left, "quiet"));
		return out;
	}
	const chatButton = (run, cls) => {
		const b = button("btn " + cls, undefined, () => cmd("run.chat", { run: run.id }));
		b.innerHTML = icon("chat");
		b.append(t("openChat"));
		return b;
	};
	function fileRow(run, c, i) {
		const b = button("file", undefined, () => cmd("run.file", { run: run.id, index: i }));
		b.innerHTML = icon("file");
		b.title = c.path || c.name;
		b.append(node("span", "ellipsis", c.name), node("span", "plus", c.created ? t("newFile") : "+" + c.added));
		if (c.removed) b.append(node("span", "minus", "−" + c.removed));
		return b;
	}
	function runHead(run, tail, title) {
		const head = node("div", "run-head"), text = names(title || runTitle(run), tail, !!title);
		if (title) text.firstChild.className = "t-lg wrap2";
		head.append(modeBadge(modeOf(run), "mid solid"), text);
		return head;
	}
	function liveTiles(run) {
		const main = node("section", "tile run-tile"), log = node("div", "run-scroll"), head = runHead(run, t("chatLater"));
		const stop = button("btn btn-danger", undefined, () => cmd("mode.stop", {}));
		stop.innerHTML = icon("stop");
		stop.append(t("stopMode"));
		head.append(node("span", "time js-elapsed", duration(run)), stop);
		const steps = (run.steps || []).slice(-12);
		steps.forEach((s, i) => {
			const el = node("div", "step" + (i === steps.length - 1 ? " now" : ""));
			el.append(node("span", "time", I.fmtTime((s.at - run.startedAt) / 1000)), node("span", "", s.text));
			log.append(el);
		});
		if (!steps.length) log.append(node("div", "step now", run.step || t("working")));
		main.append(head, log);
		const side = node("section", "tile run-tile"), files = node("div", "run-scroll");
		(run.changes || []).forEach((c, i) => files.append(fileRow(run, c, i)));
		if (!files.children.length) files.append(node("div", "line quiet", t("noChangesYet")));
		side.append(node("div", "section", t("filesTitle")), files);
		requestAnimationFrame(() => { log.scrollTop = log.scrollHeight; });
		return [main, side];
	}
	function doneTiles(run) {
		const main = node("section", "tile run-tile"), body = node("div", "run-scroll"), acts = node("div", "actions");
		const tail = [runTitle(run), t("run_" + run.state), duration(run), I.fmtDay(lang(), run.finishedAt || run.startedAt)].filter(Boolean).join(" · ");
		const head = runHead(run, tail, verdictTitle(run));
		if ((store.modes.history || []).length) head.append(button("btn btn-text", t("history"), () => { ui.showHistory = true; renderRun(); }));
		body.append(...verdictLines(run));
		if (!run.undone) (run.changes || []).forEach((c, i) => body.append(fileRow(run, c, i)));
		if (run.undone) body.append(line("undo", t("undone"), "quiet"));
		else if (!(run.changes || []).length && run.state === "done") body.append(line("file", t("noChanges"), "quiet"));
		if (run.session) acts.append(chatButton(run, "btn-solid"));
		if (run.report) acts.append(button("btn btn-ghost", t("openReport"), () => cmd("run.open", { run: run.id })));
		if ((run.changes || []).length && !run.undone) {
			acts.append(button("btn btn-ghost", t("undo"), (e, b) => {
				// Второе нажатие подтверждает: правки режима пропадут.
				if (b.dataset.sure) { cmd("run.undo", { run: run.id }); return; }
				b.dataset.sure = "1";
				b.textContent = t("undoSure");
				b.classList.add("btn-danger");
			}));
		}
		main.append(head, body, acts);
		const cards = (run.cards || []).filter((c) => c.state !== "no");
		if (!cards.length) return [main];
		const side = node("section", "tile run-tile"), list = node("div", "run-scroll");
		cards.forEach((c) => {
			const el = node("div", "card"), row = node("div", "actions");
			const text = node("div", "t-md", c.title);
			el.title = [c.why, c.plan].filter(Boolean).join("\n\n");
			const set = (state) => () => cmd("card.set", { run: run.id, card: c.id, state });
			row.append(button("btn btn-solid", t("cardDoing"), set("doing")), button("btn btn-text", t("cardNo"), set("no")));
			el.append(text);
			if (c.why) el.append(node("div", "t-sm wrap2", c.why));
			el.append(row);
			list.append(el);
		});
		side.append(node("div", "section", t("nextTitle")), list);
		return [main, side];
	}
	function historyTile() {
		const tile = node("section", "tile run-tile"), head = node("div", "run-head"), list = node("div", "run-scroll");
		head.append(node("span", "t-lg grow", t("history")), button("btn btn-text", t("back"), () => { ui.showHistory = false; renderRun(); }));
		store.modes.history.forEach((run) => {
			const row = button("agent-row", undefined, () => cmd("run.open", { run: run.id }));
			row.append(modeBadge(modeOf(run), "mid"), names(verdictTitle(run), runTitle(run)), node("span", "time", I.fmtDay(lang(), run.startedAt)));
			list.append(row);
		});
		tile.append(head, list);
		return tile;
	}
	function pickTile() {
		const tile = node("section", "tile run-tile"), head = node("div", "run-head"), list = node("div", "run-scroll");
		head.append(modeBadge(ui.pick.mode, "mid solid"), names(ui.pick.mode.name, t("pickFolder")), button("btn btn-text", t("cancel"), () => { ui.pick = null; renderRun(); }));
		ui.pick.list.forEach((f) => {
			const row = button("agent-row", undefined, () => runMode(ui.pick.mode, f.path));
			row.append(badge("folder", "mid blue"), names(f.name, f.path));
			list.append(row);
		});
		tile.append(head, list);
		return tile;
	}
	/** Режимы крупно: что сделает, сколько займёт, когда запускался. Человечка можно перетащить на любой. */
	function modeCards() {
		const wrap = node("div", "mode-wrap"), grid = node("div", "mode-cards"), foot = node("div", "mode-foot"), who = H.person("maestro", "waiting", 54);
		store.modes.list.forEach((m) => {
			const c = button("tile mode-card", undefined, () => runMode(m));
			c.dataset.card = m.id;
			c.style.setProperty("--tint", m.color);
			const top = node("div", "row-between mode-top");
			top.append(modeBadge(m, "mid solid"), node("span", "t-sm", m.lastRun ? I.fmtDay(lang(), m.lastRun) : ""));
			c.append(top, node("div", "t-lg", m.name || m.id), node("div", "t-sm mode-about", m.about || t(m.access === "edit" ? "modeEditsSub" : "modeReadsSub")),
				node("div", "t-sm mode-facts", t(m.access === "edit" ? "modeEdits" : "modeReads") + " · " + t("upTo", { n: m.minutes || 15 })));
			grid.append(c);
		});
		who.classList.add("courier");
		who.addEventListener("pointerdown", (e) => carry(e, who));
		foot.append(who, names(t("dragHint"), t("modesHintSub")));
		if ((store.modes.history || []).length) foot.append(button("btn btn-ghost", t("history"), () => { ui.showHistory = true; renderRun(); }));
		wrap.append(grid, foot);
		return wrap;
	}
	/** Перетаскивание человечка на режим: донёс — режим запустился, промахнулся — вернулся на место. */
	function carry(e, who) {
		if (e.button !== 0) return;
		e.preventDefault();
		const x = e.clientX, y = e.clientY;
		let target = null;
		const move = (m) => {
			who.classList.add("held");
			who.style.transform = `translate(${m.clientX - x}px, ${m.clientY - y}px) scale(1.12)`;
			const el = document.elementFromPoint(m.clientX, m.clientY), next = el && el.closest(".mode-card");
			if (next !== target) { if (target) target.classList.remove("near"); target = next; if (target) target.classList.add("near"); }
		};
		const end = (m) => {
			["pointermove", "pointerup", "pointercancel", "blur"].forEach((n, i) => window.removeEventListener(n, i ? end : move));
			who.classList.remove("held");
			who.style.transform = "";
			if (target) target.classList.remove("near");
			const mode = m.type === "pointerup" && target && store.modes.list.find((q) => q.id === target.dataset.card);
			if (mode) runMode(mode);
		};
		window.addEventListener("pointermove", move);
		["pointerup", "pointercancel", "blur"].forEach((n) => window.addEventListener(n, end));
	}
	function renderRun() {
		const run = store.modes.run, el = $("#run");
		let tiles;
		if (ui.pick) tiles = [pickTile()];
		else if (ui.showHistory && (store.modes.history || []).length) tiles = [historyTile()];
		else if (run) tiles = run.state === "running" ? liveTiles(run) : doneTiles(run);
		else tiles = store.modes.list.length ? [modeCards()] : [emptyBlock("wand", "blue", t("noModes"), t("noModesSub"), button("btn btn-solid", t("addExamples"), () => cmd("modes.examples", {})))];
		$("#modeChips").hidden = !run && !ui.pick;
		el.classList.toggle("one", tiles.length === 1);
		el.replaceChildren(...tiles);
	}
	/** Итог увиден, когда он на экране целиком. */
	function markSeen() {
		const run = store.modes.run;
		if (run && run.state !== "running" && !run.seen && ui.state === "open" && ui.tab === "modes") {
			run.seen = true;
			cmd("run.seen", { run: run.id });
		}
	}
	function renderVerdict(run) {
		const good = run.state === "done", head = node("div", "ask-head"), lines = node("div", "lines"), acts = node("div", "actions");
		const title = names("", "");
		title.replaceChildren(node("div", "t-lg wrap2", verdictTitle(run)), node("div", "t-sm ellipsis", [runTitle(run), duration(run)].join(" · ")));
		head.append(badge(good ? "check" : "alert", "big " + (good ? "ok" : "err")), title);
		head.append(iconButton("x", t("dismiss"), () => { store.verdictUntil = 0; cmd("run.seen", { run: run.id }); syncDisplay(); }));
		lines.append(...verdictLines(run, true));
		const n = (run.changes || []).length;
		if (good) lines.append(line("file", n ? t("filesChanged", { n }) : t("noChanges"), "quiet"));
		acts.append(button("btn btn-solid", t("details"), () => openTab("modes")));
		if (run.session) acts.append(chatButton(run, "btn-ghost"));
		$("#viewVerdict").replaceChildren(head, lines, acts);
	}

	/* ---------- задания и полка ---------- */
	const BOARD = { ready: ["list", "blue"], sent: ["clock", "wait"], review: ["eye", "wait"], accepted: ["check", "ok"] };
	function renderBoard() {
		const el = $("#boardList");
		if (!store.board.length) { el.replaceChildren(emptyBlock("list", "blue", t("noBoard"), t("noBoardSub"))); return; }
		el.replaceChildren(...store.board.map((b) => {
			const row = node("div", "item"), acts = node("div", "item-acts"), look = BOARD[b.state] || BOARD.ready;
			acts.append(button("btn " + (b.state === "ready" ? "btn-solid" : "btn-ghost"), t("copyLine"), (e, btn) => {
				cmd("board.copy", { id: b.id });
				btn.textContent = t("copied");
				setTimeout(() => { btn.textContent = t("copyLine"); }, 1200);
			}), button("btn btn-text", t(b.report ? "openReport" : "openFile"), () => cmd("board.open", { id: b.id })));
			row.append(badge(look[0] === "eye" ? "shield" : look[0], "mid " + look[1]), names(b.title || "", [b.state ? t("board_" + b.state) : "", I.fmtAgo(lang(), b.at)].filter(Boolean).join(" · ")), acts);
			return row;
		}));
	}
	/** Полка: плитки с картинкой. Нажал — выбрал, потянул — вытащил, дважды — открыл. */
	function shelfTile(f) {
		const el = node("div", "file-tile" + (ui.picked.has(f.id) ? " picked" : "")), pic = node("div", "file-pic"), acts = node("div", "file-acts");
		el.dataset.id = f.id;
		el.title = f.path || f.name;
		if (f.thumb) {
			const img = node("img", f.kind === "image" ? "photo" : "sign");
			img.src = f.thumb;
			img.alt = "";
			pic.append(img);
		} else pic.innerHTML = icon(f.kind === "folder" ? "folder" : "file");
		acts.append(iconButton("chat", t("shelfGive"), () => giveFiles([f])), iconButton("copy", t("shelfCopy"), (e, b) => {
			cmd("shelf.copy", { id: f.id });
			b.innerHTML = icon("check");
			setTimeout(() => { b.innerHTML = icon("copy"); }, 1200);
		}), iconButton("x", t("remove"), () => { ui.picked.delete(f.id); el.classList.add("gone"); setTimeout(() => cmd("shelf.remove", { id: f.id }), M.isReduced() ? 0 : 140); }));
		const name = node("div", "file-name"), dot = (f.name || "").lastIndexOf("."), end = dot > 3 && f.name.length - dot < 7 ? f.name.slice(dot - 2) : "";
		// длинное имя сокращается в середине: конец и расширение видны всегда
		let head = end ? f.name.slice(0, -end.length) : f.name || f.path || "", mid = "";
		while (head.length > 3 && textWidth(head + mid + end, 12) > 112) { head = head.slice(0, -1).trimEnd(); mid = "…"; }
		name.textContent = head + mid + end;
		pic.append(acts);
		el.append(pic, name, node("div", "file-size", f.size ? I.fmtSize(f.size, lang()) : t("kind_" + (f.kind || "file"))));
		el.addEventListener("pointerdown", (e) => {
			if (e.button !== 0 || e.target.closest("button")) return;
			const x = e.clientX, y = e.clientY;
			const off = () => { window.removeEventListener("pointermove", mv); window.removeEventListener("pointerup", up); };
			// перетаскивание начинается, пока мышь зажата
			const mv = (m) => { if (Math.hypot(m.clientX - x, m.clientY - y) < 5) return; off(); cmd("shelf.dragOut", { id: f.id }); };
			const up = () => { off(); if (!ui.picked.delete(f.id)) ui.picked.add(f.id); el.classList.toggle("picked"); renderShelfBar(); };
			window.addEventListener("pointermove", mv);
			window.addEventListener("pointerup", up);
		});
		el.addEventListener("dblclick", () => cmd("shelf.open", { id: f.id }));
		return el;
	}
	const chosen = () => (ui.picked.size ? store.shelf.filter((f) => ui.picked.has(f.id)) : store.shelf);
	/** Отдать файлы чату: работает один — сразу ему, несколько — спросить, кому. */
	function giveFiles(files) {
		const live = agents().filter((a) => a.state === "working" || a.state === "waiting");
		const give = (a) => {
			ui.giving = null;
			cmd("agent.say", { session: a.id, text: files.map((f) => t("shelfFile", { p: f.path })).join("\n") }).then((r) => { if (r && r.ok !== false) shelfSay(t("sayDone")); });
			renderShelf();
		};
		if (!live.length) { shelfSay(t("shelfGiveNone")); return; }
		if (live.length === 1) { give(live[0]); return; }
		ui.giving = { live, give };
		renderShelf();
		syncShape();
	}
	function shelfSay(text) {
		ui.shelfNote = text;
		renderShelfBar();
		later("shelf", 3600, () => { ui.shelfNote = ""; renderShelfBar(); });
	}
	function makeFiles(what) {
		if (ui.making) return;
		ui.making = what;
		renderShelfBar();
		B.invoke("shelf.make", { what, ids: [...ui.picked] }).then((r) => {
			ui.making = "";
			if (r && r.ok) { ui.picked.clear(); renderShelf(); }
			shelfSay(r && r.ok ? t("shelfMade", { n: r.names && r.names.length === 1 ? r.names[0] : (r.names || []).length }) : (r && r.error) || t("error"));
		});
	}
	function renderShelfBar() {
		const bar = $("#shelfBar"), n = ui.picked.size, photos = chosen().some((f) => f.kind === "image");
		bar.hidden = !store.shelf.length;
		const act = (what, key) => { const b = button("btn btn-ghost", t(key), () => makeFiles(what)); b.disabled = !!ui.making; return b; };
		bar.replaceChildren(node("span", "t-sm grow ellipsis", ui.making ? t("shelfWork") : ui.shelfNote || t(n ? "shelfPicked" : "shelfCount", { n: n || store.shelf.length })),
			...(photos ? [act("small", "shelfSmall"), act("jpg", "shelfJpg"), act("pdf", "shelfPdf")] : []), act("zip", "shelfZip"),
			button("btn btn-ghost", t("shelfGive"), () => giveFiles(chosen())), button("btn btn-text", t("shelfClear"), () => { ui.picked.clear(); cmd("shelf.clear", {}); }));
	}
	function renderShelf() {
		const el = $("#shelfList"), had = ui.shelfSeen;
		[...ui.picked].forEach((id) => { if (!store.shelf.some((f) => f.id === id)) ui.picked.delete(id); });
		if (store.shelf.length) el.replaceChildren(...store.shelf.slice().reverse().map((f) => { const tile = shelfTile(f); if (had && !had.has(f.id)) tile.classList.add("fresh"); return tile; }));
		else el.replaceChildren(emptyBlock("tray", "blue", t("noShelf"), t("noShelfSub")));
		el.classList.toggle("none", !store.shelf.length);
		ui.shelfSeen = new Set(store.shelf.map((f) => f.id));
		const give = $("#shelfGive");
		give.hidden = !ui.giving;
		if (ui.giving) give.replaceChildren(node("span", "t-sm", t("shelfGiveTo")), ...ui.giving.live.slice(0, 4).map((a) => { const b = button("give-to", undefined, () => ui.giving && ui.giving.give(a)); b.append(H.person(a.id, "working", 34), node("span", "ellipsis", agentName(a))); return b; }), iconButton("x", t("cancel"), () => { ui.giving = null; renderShelf(); syncShape(); }));
		renderShelfBar();
	}
	function renderTabs() {
		const n = P.countMeta(store), counts = {
			home: n.waitingCount, modes: n.freshRun ? 1 : 0,
			board: store.board.filter((b) => (b.state === "ready" || b.state === "review") && Date.now() - b.at < 2 * 86400000).length, shelf: store.shelf.length, tools: 0,
		};
		// режимы и задания можно убрать в настройках; итог запуска посмотреть можно всегда
		const off = (id) => (id === "shelf" ? store.settings.shelf === false : id === "home" || id === "tools" ? false : store.settings.modes === false && !(id === "modes" && (ui.tab === id || running() || n.freshRun)));
		if (off(ui.tab)) ui.tab = "home";
		$$(".tab").forEach((el) => {
			const id = el.dataset.tab, on = id === ui.tab, count = counts[id] || 0;
			el.hidden = off(id);
			el.classList.toggle("active", on);
			el.setAttribute("aria-selected", String(on));
			el.setAttribute("aria-label", t("tab_" + id));
			el.title = t("tab_" + id);
			$(".tab-name", el).textContent = t("tab_" + id);
			$(".tab-badge", el).hidden = !count;
			$(".tab-badge", el).textContent = count;
			// янтарный — только то, что ждёт человека; остальное просто число
			$(".tab-badge", el).classList.toggle("calls", id === "home" || id === "modes");
		});
		const live = $(".tab.active"), pill = $("#tabPill");
		if (live && live.offsetWidth) { pill.style.width = live.offsetWidth + "px"; pill.style.transform = `translateX(${live.offsetLeft}px)`; }
		$$(".pane").forEach((el) => {
			const on = el.dataset.pane === ui.tab;
			if (on && !el.classList.contains("active")) el.style.setProperty("--from", (TABS.indexOf(ui.tab) >= TABS.indexOf(ui.wasTab || "home") ? 18 : -18) + "px");
			el.classList.toggle("active", on);
		});
		ui.wasTab = ui.tab;
	}
	function openTab(id) {
		ui.tab = id;
		ui.mode = "open";
		renderTabs();
		renderRun();
		if (id === "tools") renderTools();
		syncDisplay();
	}
	function setMode(mode) {
		ui.mode = mode;
		if (mode !== "open") { ui.pick = null; ui.showHistory = false; if (ui.giving) { ui.giving = null; renderShelf(); } if (ui.sayTo) openSay(null); }
		syncDisplay();
	}

	/* ---------- таймер и секундомер ---------- */
	const timerText = () => I.fmtTime(Math.max(0, Math.ceil((store.timerEnd - Date.now()) / 1000)));
	const watchMs = () => ui.watchKept + (store.watchStart ? Date.now() - store.watchStart : 0);
	const clockText = () => (store.timerEnd ? timerText() : I.fmtTime(Math.floor(watchMs() / 1000)));
	const TICKS = Array.from({ length: 60 }, (_, i) => {
		const l = document.createElementNS("http://www.w3.org/2000/svg", "line"), a = i * 6 * Math.PI / 180, r = i % 5 ? 66 : 62;
		[["x1", 80 + Math.sin(a) * r], ["y1", 80 - Math.cos(a) * r], ["x2", 80 + Math.sin(a) * 74], ["y2", 80 - Math.cos(a) * 74]].forEach(([k, v]) => l.setAttribute(k, v.toFixed(2)));
		$("#dialTicks").append(l);
		return l;
	});
	function setTimer(end) {
		store.timerEnd = end;
		localStorage.maestroTimer = end;
		clearInterval(ui.timerTick);
		if (end) ui.timerTick = setInterval(() => {
			if (Date.now() < store.timerEnd) { showTimer(); return; }
			setTimer(0);
			chime(880, 1175);
			showLine(t("timerDone"));
		}, 1000);
		if (end) ui.clock = "timer";
		showTimer();
		syncDisplay();
	}
	/** Секундомер: "go" — идёт, "hold" — пауза, "zero" — сначала. */
	function setWatch(act) {
		ui.watchKept = act === "zero" ? 0 : watchMs();
		store.watchStart = act === "go" ? Date.now() : 0;
		clearInterval(ui.watchTick);
		if (act === "go") ui.watchTick = setInterval(showTimer, 1000);
		showTimer();
		syncDisplay();
	}
	function setMinutes(n) {
		ui.minutes = Math.max(1, Math.min(60, Math.round(n)));
		localStorage.maestroDial = ui.minutes;
		showTimer();
	}
	/** Заведённый таймер виден и поверх работы чатов, и рядом с музыкой. */
	const idleClock = () => { const l = $("#idleLabel"); if (!ui.ticks) l.textContent = clockText(); else { if (!l.firstElementChild) l.innerHTML = icon("clock") + "<span></span>"; l.lastElementChild.textContent = clockText(); } };
	function showTimer() {
		const on = !!store.timerEnd, any = on || !!store.watchStart, chip = $("#btnTimer"), watch = ui.clock === "watch";
		$("span", chip).textContent = any ? clockText() : "";
		chip.hidden = !any;
		if (any && ui.state === "idle" && (ui.idleKind === "timer" || ui.ticks)) idleClock();
		const key = [ui.clock, on, !!store.watchStart, !!ui.watchKept, lang()].join();
		if (key !== ui.clockKey) { ui.clockKey = key; renderClock(); }
		if (ui.mode !== "open" || ui.tab !== "tools") return;
		// деления: заведённые минуты горят и гаснут по одной, белое бежит раз в минуту
		const left = on ? (store.timerEnd - Date.now()) / 1000 : 0, sec = watch ? Math.floor(watchMs() / 1000) : Math.ceil(left);
		const lit = watch ? Math.min(60, Math.floor(sec / 60)) : on ? Math.min(60, Math.ceil(left / 60)) : ui.minutes, run = watch ? sec % 60 : on ? sec % 60 : -1;
		TICKS.forEach((l, i) => { l.setAttribute("class", (i < lit ? "lit" : "") + (i === run && (on || watch) ? " run" : "")); });
		$("#dialText").textContent = watch ? I.fmtTime(sec) : on ? timerText() : ui.minutes + ":00";
		$("#dialSub").textContent = watch ? "" : on ? t("dialUntil", { t: new Date(store.timerEnd).toLocaleTimeString(lang() === "ru" ? "ru-RU" : "en-GB", { hour: "2-digit", minute: "2-digit" }) }) : t("dialHint");
		$("#dial").setAttribute("aria-valuenow", ui.minutes);
		$("#dial").classList.toggle("on", watch ? !!store.watchStart : on);
	}
	function renderClock() {
		const watch = ui.clock === "watch", on = !!store.timerEnd, acts = $("#clockActs"), set = $("#presets");
		$$("#clockSeg button").forEach((b) => { b.classList.toggle("active", b.dataset.clock === ui.clock); b.setAttribute("aria-pressed", String(b.dataset.clock === ui.clock)); });
		$("#dial").classList.toggle("watch", watch);
		set.hidden = watch || on;
		set.replaceChildren(...[5, 15, 25, 50].map((n) => { const b = button("btn btn-ghost", String(n), () => setMinutes(n)); b.setAttribute("aria-label", t("nMin", { n })); return b; }));
		if (watch) acts.replaceChildren(button("btn " + (store.watchStart ? "btn-ghost" : "btn-solid"), t(store.watchStart ? "pause" : ui.watchKept ? "resume" : "start"), () => setWatch(store.watchStart ? "hold" : "go")), ...(store.watchStart || ui.watchKept ? [button("btn btn-ghost", t("timerStop"), () => setWatch("zero"))] : []));
		else acts.replaceChildren(...(on ? [button("btn btn-ghost", t("plusMin", { n: 5 }), () => setTimer(store.timerEnd + 300000)), button("btn btn-ghost", t("timerStop"), () => setTimer(0))] : [button("btn btn-solid", t("start"), () => setTimer(Date.now() + ui.minutes * 60000))]));
	}

	/* ---------- инструменты: заметка, день, не засыпать, нагрузка ---------- */
	/** Чат закончил ответ: +1 к сегодняшнему дню и время работы. */
	function countDone(took, g) {
		S.add(took, g.id, g.project);
		if (ui.state === "open" && ui.tab === "tools") renderTools();
	}
	function renderTools() {
		const week = S.week(), top = Math.max(1, ...week.map((w) => w[1][0])), now = week[6][1];
		$("#today").replaceChildren(node("b", "", String(now[0])), node("span", "t-sm", I.form(lang(), now[0], "answers") + (now[1] > 59000 ? " · " + I.fmtSpan(lang(), now[1]) : "")));
		$("#weekBars").replaceChildren(...week.map(([d, v], i) => {
			const el = node("span", i === 6 ? "now" : ""), bar = node("i");
			bar.style.height = Math.max(3, Math.round(42 * v[0] / top)) + "px";
			el.title = v[0] + " " + I.form(lang(), v[0], "answers");
			el.append(bar, node("em", "", d.toLocaleDateString(lang() === "ru" ? "ru-RU" : "en-GB", { weekday: "narrow" })));
			return el;
		}));
		$("#awake").setAttribute("aria-checked", String(!!ui.awake));
		showTimer();
	}
	function pollLoad() {
		B.invoke("system", {}).then((r) => {
			const list = [["cpu", "cpuLabel"], ["mem", "memLabel"]].filter(([k]) => r && typeof r[k] === "number");
			$("#load").replaceChildren(...list.map(([k, name]) => {
				const el = node("div", r[k] >= 90 ? "err" : r[k] >= 75 ? "wait" : ""), bar = node("i");
				bar.style.setProperty("--v", r[k] + "%");
				el.append(node("span", "", t(name)), bar, node("span", "mono", r[k] + "%"));
				return el;
			}));
		});
	}
	function saveNote() {
		const el = $("#note"), text = el.value.trim();
		if (!text) { el.focus(); return; }
		B.invoke("note.add", { text }).then((r) => {
			const ok = r && r.ok;
			if (ok) el.value = "";
			$("#noteState").textContent = ok ? t("noteSaved") : (r && r.error) || t("updateFailed");
			later("note", 4000, () => { $("#noteState").textContent = ""; });
		});
	}

	/* ---------- свёрнутый остров и короткие строки ---------- */
	/** Сколько уже идёт самый долгий ответ: вместо «1 в работе» — живое время. */
	const workSince = () => store.agents.filter((a) => a.state === "working").reduce((m, a) => Math.min(m, a.since || m), Date.now());
	const workText = () => I.fmtTime(Math.floor((Date.now() - workSince()) / 1000));
	function renderIdle(res) {
		const kind = ui.idleKind, n = res.badge, tr = activeTrack();
		const music = kind === "music" || kind === "both";
		const mark = $("#idleMark"), label = $("#idleLabel"), crew = agents().filter((a) => a.state === "working" || a.state === "waiting").slice(0, 3);
		$("#idleThumb").hidden = !music || !(tr && tr.cover);
		mark.hidden = kind !== "timer" && kind !== "result" && !(music && !(tr && tr.cover));
		mark.className = "badge " + (kind === "timer" ? "wait" : kind === "result" ? (n.freshRun === "done" ? "ok" : "err") : "");
		mark.innerHTML = icon(kind === "timer" ? "clock" : kind === "result" ? (n.freshRun === "done" ? "check" : "alert") : "note");
		ui.ticks = (music || kind === "agents") && !n.waitingCount && !!(store.timerEnd || store.watchStart);
		label.hidden = music && !n.waitingCount && !ui.ticks;
		island.classList.toggle("asks", n.waitingCount > 0);
		label.classList.toggle("wait", n.waitingCount > 0);
		if (ui.ticks || kind === "timer") idleClock();
		else label.textContent = kind === "result" ? t("resultReady") : n.waitingCount ? t(music ? "waitShort" : "waiting") : workText();
		$("#idleBars").hidden = !music;
		const five = store.limits && store.limits.fiveHour, lim = $("#idleLimit");
		lim.hidden = (kind !== "agents" && kind !== "both") || !five || typeof five.used !== "number";
		if (!lim.hidden) { lim.className = "idle-limit " + (five.used >= 90 ? "err" : five.used >= 70 ? "wait" : ""); lim.firstChild.style.width = Math.min(100, five.used) + "%"; }
		// перерисовываем человечков только при смене состава: иначе они дёргаются на каждом событии
		ui.crewN = Math.max(1, crew.length);
		ui.crewWaits = n.waitingCount > 0;
		ui.longRun = Date.now() - workSince() > 3590000;
		const key = kind + crew.map((a) => a.id + a.state).join();
		if (key !== ui.crewKey) {
			ui.crewKey = key;
			$("#idlePeople").replaceChildren(...(kind === "agents" ? crew.map((a) => personOf(a, 34)) : []));
			$("#idleCrew").replaceChildren(...(kind === "both" ? crew.map((a) => personOf(a, 34)) : []));
		}
		H.wake(() => M.isReduced() || store.window.state === "hidden");
	}
	/** Что показать, когда навёл мышь: работу режима, музыку, агентов или часы. */
	function renderHover() {
		const run = store.modes.run, list = agents().slice(0, 3), box = $("#hoverList");
		ui.hoverKind = running() ? "run" : activeTrack() ? "player" : list.length ? "agents" : "clock";
		$("#hoverPlayer").hidden = ui.hoverKind !== "player";
		$("#hoverStudio").hidden = ui.hoverKind !== "agents";
		box.hidden = ui.hoverKind === "player" || ui.hoverKind === "agents";
		if (ui.hoverKind === "run") {
			const head = runHead(run, t("modeLive"));
			head.append(node("span", "time js-elapsed", duration(run)), iconButton("stop", t("stopMode"), () => cmd("mode.stop", {})));
			const steps = (run.steps || []).slice(-3);
			box.replaceChildren(head, ...steps.map((s, i) => {
				const el = node("div", "step" + (i === steps.length - 1 ? " now" : ""));
				el.append(node("span", "ellipsis", s.text));
				return el;
			}));
		} else if (ui.hoverKind === "clock") {
			const now = new Date(), loc = lang() === "ru" ? "ru-RU" : "en-GB", row = node("div", "row-between");
			const date = names("", "");
			date.replaceChildren(node("div", "t-lg", now.toLocaleDateString(loc, { weekday: "long" })), node("div", "t-sm", now.toLocaleDateString(loc, { day: "numeric", month: "long" })));
			row.append(date, node("div", "big-clock", now.toLocaleTimeString(loc, { hour: "2-digit", minute: "2-digit" })));
			row.lastChild.style.margin = "0";
			box.replaceChildren(row);
		}
	}
	const SHELL = /^(bash|shell|powershell)/i;
	function renderPermission(ask) {
		const hp = I.humanPermission(lang(), ask), shell = SHELL.test(ask.tool || "") && ask.text;
		if (ui.permKey !== ask.id) { ui.permKey = ask.id; $("#permWho").replaceChildren(asker(ask)); }
		H.wake(() => M.isReduced());
		$("#permHeadline").textContent = shell && hp.headline.indexOf(ask.text) >= 0 ? t("permRun") : hp.headline;
		$("#permSub").textContent = [ask.danger && t("permDanger"), ask.project, ask.detail || (!shell && hp.sub !== ask.text && hp.sub)].filter(Boolean).join(" · ");
		$("#permCmd").textContent = shell || "";
		$("#permCmd").hidden = !shell;
		$("#btnAlways").hidden = ask.always === false || !!ask.danger;
		$("#btnAllow").className = "btn " + (ask.danger ? "btn-danger" : "btn-solid");
		$("#btnDeny").className = "btn " + (ask.danger ? "btn-solid" : "btn-ghost");
	}
	function renderQuestion(ask) {
		if (ui.qAskId !== ask.id) {
			Object.assign(ui, { qAskId: ask.id, qIdx: 0, qAnswers: {}, qSelected: {} });
			$("#qInput").value = "";
			$("#qWho").replaceChildren(asker(ask));
		}
		H.wake(() => M.isReduced());
		const qs = Array.isArray(ask.questions) ? ask.questions : [], q = qs[ui.qIdx] || qs[0];
		if (!q) return;
		$("#qTitle").textContent = q.question || q.header || "";
		$("#qStep").textContent = [ask.project, qs.length > 1 ? t("questionStep", { i: ui.qIdx + 1, n: qs.length }) : ""].filter(Boolean).join(" · ");
		$("#btnQBack").hidden = ui.qIdx <= 0;
		const chosen = ui.qSelected[ui.qIdx] || [];
		$("#qOptions").replaceChildren(...(q.options || []).map((opt, i) => {
			const on = chosen.indexOf(opt.label) >= 0, b = button("q-opt" + (on ? " selected" : ""), undefined, () => pickOption(ask, q, opt.label));
			const key = node("span", "q-key", String(i + 1));
			if (on) key.innerHTML = "✓";
			b.append(key, names(opt.label || "", opt.description));
			return b;
		}));
		syncSend();
	}
	function syncSend() {
		const sel = ui.qSelected[ui.qIdx] || [];
		$("#btnQSend").hidden = !$("#qInput").value.trim() && !sel.length;
		$("#btnQSend").textContent = t("send") + (sel.length ? " · " + sel.length : "");
	}
	function pickOption(ask, q, label) {
		if (!q.multiSelect) { advanceQuestion(ask, q, label); return; }
		const list = ui.qSelected[ui.qIdx] || (ui.qSelected[ui.qIdx] = []), at = list.indexOf(label);
		if (at >= 0) list.splice(at, 1); else list.push(label);
		renderQuestion(ask);
	}
	function advanceQuestion(ask, q, value) {
		ui.qAnswers[q.question || q.header || String(ui.qIdx)] = value;
		if (ui.qIdx + 1 < (ask.questions || []).length) {
			ui.qIdx++;
			$("#qInput").value = "";
			renderQuestion(ask);
			syncShape();
			return;
		}
		cmd("ask.reply", { id: ask.id, answers: ui.qAnswers });
		ui.qAskId = null;
		showLine(t("answeredLine", { p: ask.project || "Claude" }));
	}
	function renderError(err) {
		// чужой оборвавшийся сеанс не должен висеть на экране, пока его не закроют рукой
		if (err.agent && !ui.timers.err) {
			const hide = () => {
				if (ui.pointingInside) { later("err", 2000, hide); return; }
				store.errorAgentDismissed = true;
				syncDisplay();
			};
			later("err", 8000, hide);
		}
		$("#errText").textContent = err.text || t("error");
		const act = $("#btnErrAction"), a = err.action;
		act.hidden = !(a && a.label);
		act.textContent = (a && a.label) || "";
		act.onclick = () => {
			if (a.cmd) cmd(a.cmd, {});
			store.errorDismissed = true;
			syncDisplay();
		};
	}
	/** Чат закончил: кто, сколько работал, чем кончил, и кнопка туда. */
	function renderReady(r) {
		const a = r.agent, card = $("#readyCard");
		$("#readyLine").hidden = !!a;
		card.hidden = !a;
		$("#readyText").textContent = r.text || t("done");
		if (!a) return;
		const text = names(agentName(a), undefined, true), open = button("btn btn-solid", t("openChat"), () => { focusAgent(a); hideReady(); });
		text.append(node("div", "t-sm mono", [a.title && a.project, r.took > 59000 ? t("doneIn", { t: I.fmtLeft(lang(), Date.now() + r.took) }) : t("done")].filter(Boolean).join(" · ")), node("div", "t-sm wrap2 said", a.lastMessage || ""));
		card.replaceChildren(H.person(a.id, "done", 72), text, open);
	}
	/** Строка-ответ: что решено и что теперь делает чат. Галочка рисуется на глазах. */
	function showLine(text, tone) {
		showReady(text, undefined, tone);
	}
	function textWidth(text, size) {
		const g = (textWidth.g = textWidth.g || document.createElement("canvas").getContext("2d"));
		g.font = "500 " + (size || 13) + "px Geist, 'Segoe UI', sans-serif";
		return Math.ceil(g.measureText(text).width);
	}
	function hideReady() { cancel("ready"); store.ready = null; syncDisplay(); }
	function renderWork(run) {
		const box = $("#workIcon"), fresh = modeBadge(modeOf(run), "solid");
		box.className = fresh.className;
		box.style.cssText = fresh.style.cssText;
		box.innerHTML = fresh.innerHTML;
		$("#workName").textContent = runTitle(run);
		$("#workText").textContent = run.step || "";
		$("#workTime").textContent = duration(run);
	}
	const HUD = { volume: ["vol", "volumeLabel"], mute: ["mute", "muteLabel"], mic: ["mic", "micLabel"], battery: ["battery", "batteryLabel"], brightness: ["sun", "brightnessLabel"], charger: ["plug", "chargerOn"], device: ["headphones", "deviceLabel"], track: ["note", "volumeLabel"] };
	function renderHud(hud) {
		const look = HUD[hud.kind] || HUD.volume, v = Math.round(Math.max(0, Math.min(1, Number(hud.value) || 0)) * 100), plain = hud.kind === "device" || hud.kind === "track";
		$("#hudUse").setAttribute("href", "#i-" + look[0]);
		$("#hudLabel").textContent = hud.text || t(hud.kind === "charger" && !hud.on ? "chargerOff" : look[1]);
		$("#hudBar").hidden = $("#hudVal").hidden = plain;
		$("#hudBarFill").style.width = (hud.kind === "mute" ? 0 : v) + "%";
		$("#hudVal").textContent = (hud.kind === "mute" ? 0 : v) + "%";
	}
	function renderUpdate(u) {
		const p = Math.round((u.progress || 0) * 100), key = { downloading: "updateDownloading", ready: "updateReady", failed: "updateFailed" }[u.state] || "updateAvail";
		$("#updateTitle").textContent = t(key, { v: u.version || "", p });
		$("#updateBar").hidden = $("#btnUpdateInstall").hidden = u.state !== "downloading";
		$("#btnUpdateInstall").hidden = u.state === "downloading";
		$("#updateBarFill").style.width = p + "%";
		$("#btnUpdateInstall").textContent = t(u.state === "failed" ? "updateCheck" : u.state === "ready" ? "restart" : "updateInstall");
		$("#btnUpdateInstall").onclick = () => cmd(u.state === "failed" ? "update.check" : "update.install", {});
	}
	/** Первый запуск: человек машет, одна кнопка. Не подключён Claude Code — подключает она же. */
	function renderWelcome() {
		const link = store.settings.claudeConnected === false;
		if (!$("#onboardWho").firstChild) $("#onboardWho").append(H.person("maestro", "waiting", 72));
		H.wake(() => M.isReduced());
		$("#onboardTitle").textContent = t("welcomeTitle");
		$("#onboardSub").textContent = t(link ? "welcomeSubConnect" : "welcomeSub");
		$("#btnOnboardStart").textContent = t(link ? "welcomeConnect" : "welcomeStart");
	}
	function renderAll() {
		renderTabs();
		renderPlayer();
		renderClaude();
		renderModes();
		renderBoard();
		renderShelf();
		showTimer();
		syncDisplay();
	}

	/* ---------- что показать сейчас ---------- */
	function syncLoops() {
		const seen = store.window.state !== "hidden", big = seen && (ui.state === "hover" || ui.state === "open");
		const tr = activeTrack(), bands = !!(tr && tr.playing) && ((seen && ui.state === "idle") || big);
		if (bands !== ui.bandsOn) { ui.bandsOn = bands; cmd("bands", { on: bands }); if (!bands) island.classList.remove("heard"); }
		const clock = big || (seen && ui.state === "work");
		if (clock && !ui.clockTick) ui.clockTick = setInterval(() => {
			tickClock();
			if (running()) {
				$$(".js-elapsed").forEach((el) => { el.textContent = duration(store.modes.run); });
				$("#workTime").textContent = duration(store.modes.run);
			}
		}, 1000);
		if (!clock && ui.clockTick) { clearInterval(ui.clockTick); ui.clockTick = 0; }
		const beat = seen && ui.state === "idle" && ui.idleKind === "agents" && !ui.crewWaits && !ui.ticks;
		if (beat && !ui.workTick) ui.workTick = setInterval(() => { $("#idleLabel").textContent = workText(); }, 1000);
		if (!beat && ui.workTick) { clearInterval(ui.workTick); ui.workTick = 0; }
		const load = seen && ui.state === "open" && ui.tab === "tools";
		if (load && !ui.loadTick) { pollLoad(); later("load", 700, pollLoad); ui.loadTick = setInterval(pollLoad, 2500); }
		if (!load && ui.loadTick) { clearInterval(ui.loadTick); ui.loadTick = 0; }
		if (big) tickClock();
		// звук не слышно (наушники в монопольном режиме, чужой плеер): волна дышит сама, а не стоит
		if (bands) later("heard", 1500, () => { if (Date.now() - ui.heardAt > 1400) island.classList.remove("heard"); });
	}
	function syncDisplay() {
		const res = P.resolve(store), was = ui.state;
		let next = res.state;
		if (store.onboardingOverlay) next = "onboarding";
		else if (store.updateOverlay && res.priority > 2) { next = "update"; renderUpdate(store.update); }
		else if (res.priority >= 4 && ui.mode === "open") next = "open";
		else if (res.priority > 4 && ui.mode === "hover") next = "hover";
		ui.state = next;
		ui.idleKind = res.idleKind || "empty";
		if (next === "onboarding") renderWelcome();
		else if (next === "open" && ui.tab === "tools") showTimer();
		else if (next === "idle") renderIdle(res);
		else if (next === "hover") renderHover();
		else if (next === "permission") renderPermission(res.item);
		else if (next === "question") {
			const key = res.item.id + ":" + ui.qIdx + lang();
			if (was !== next || key !== ui.qKey) { ui.qKey = key; renderQuestion(res.item); }
		} else if (next === "verdict") renderVerdict(res.item);
		else if (next === "error") renderError(res.item);
		else if (next === "ready") renderReady(res.item);
		else if (next === "work") renderWork(res.item);
		else if (next === "hud") renderHud(res.item);
		island.dataset.state = next;
		island.dataset.idle = ui.idleKind;
		island.classList.toggle("tall-ready", next === "ready" && !!res.item.agent);
		markSeen();
		tellLevels();
		syncFocus();
		syncLoops();
		syncShape();
		syncStudios();
	}
	/** Программа прячет показатель громкости Windows, только пока остров готов показать её сам. */
	function tellLevels() {
		const on = P.showsLevels(store) && ui.mode !== "open" && !store.onboardingOverlay && !store.updateOverlay;
		if (on === ui.levelsOn) return;
		ui.levelsOn = on;
		cmd("levels.ready", { on });
	}
	// тихие часы начинаются и кончаются без событий
	setInterval(tellLevels, 30000);
	function syncFocus() {
		const asking = ui.state === "question" || ui.state === "permission";
		if (!asking) ui.askFocus = false;
		const want = ui.state === "open" || (asking && ui.askFocus) ? "open" : ui.state === "hover" || asking || ui.state === "verdict" ? "hover" : false;
		if (want === ui.lastFocus) return;
		ui.lastFocus = want;
		cmd("mode", { open: want });
	}
	function onRunEvent(ev) {
		const prev = store.modes.run, run = ev.run || null;
		store.modes = { list: ev.list || [], run, history: ev.history || [] };
		if (run && run.state !== "running" && prev && prev.id === run.id && prev.state === "running") {
			// Работа закончилась на глазах: итог выходит сам и ждёт 25 секунд.
			ui.pick = null;
			if (run.state === "stopped") cmd("run.seen", { run: run.id });
			else if (!P.isQuiet(store.settings)) {
				if (!(ui.mode === "open" && ui.tab === "modes")) {
					store.verdictUntil = Date.now() + P.VERDICT_MS;
					hideVerdictLater(P.VERDICT_MS);
				}
				chime(784, run.state === "done" ? 1047 : 587);
			}
		}
		renderModes();
		renderTabs();
		syncDisplay();
	}
	function hideVerdictLater(ms) {
		later("verdict", ms, () => {
			if (ui.pointingInside && ui.state === "verdict") { store.verdictUntil = Date.now() + 4000; hideVerdictLater(3000); return; }
			store.verdictUntil = 0;
			syncDisplay();
		});
	}
	function onEvent(ev) {
		switch (ev.type) {
			case "media": {
				const before = activeTrack();
				store.media = { players: ev.players || [], active: ev.active || null };
				const after = activeTrack();
				if (before && after && after.playing && after.title && before.title && before.title !== after.title && ui.state === "idle") {
					onEvent({ type: "hud", kind: "track", text: [after.title, after.artist].filter(Boolean).join(" — ") });
				}
				renderPlayer();
				syncDisplay();
				break;
			}
			case "bands":
				if (Array.isArray(ev.v) && ui.bandsOn) drawBars(ev.v);
				break;
			case "agents": {
				const was = {}, errKey = (l) => l.filter((g) => g.state === "error").map((g) => g.id + g.action).join();
				store.agents.forEach((g) => { was[g.id] = g.state; });
				if (errKey(ev.list || []) !== errKey(store.agents)) { store.errorAgentDismissed = false; cancel("err"); }
				store.agents = ev.list || [];
				H.setLooks(store.agents);
				store.agents.forEach((g) => {
					if (g.state === "working" && was[g.id] !== "working" && was[g.id] !== "waiting") ui.startedAt[g.id] = g.since || Date.now();
					if (g.state === "done" && (was[g.id] === "working" || was[g.id] === "waiting")) {
						const took = ui.startedAt[g.id] ? Date.now() - ui.startedAt[g.id] : 0;
						countDone(took, g);
						announce(agentName(g), { agent: g, took });
					}
				});
				renderClaude();
				renderPlayer();
				syncDisplay();
				break;
			}
			case "ask": {
				const known = store.asks.map((a) => a.id);
				store.asks = ev.list || [];
				if (store.asks.some((a) => known.indexOf(a.id) < 0)) chime(660, 880);
				renderTabs();
				syncDisplay();
				break;
			}
			case "limits":
				store.limits = { fiveHour: ev.fiveHour, week: ev.week, at: ev.at };
				renderClaude();
				break;
			case "modes":
				onRunEvent(ev);
				break;
			case "board":
				store.board = ev.list || [];
				renderBoard();
				renderTabs();
				if (ui.state === "open") syncShape();
				break;
			case "shelf":
				store.shelf = ev.list || [];
				renderShelf();
				renderTabs();
				if (ui.state === "open") syncShape();
				break;
			case "drag":
				// файл несут над островом: полка открывается сама и ждёт его
				ui.dropping = ev.on;
				island.classList.toggle("dropping", ev.on);
				if (ev.on && store.settings.shelf !== false) openTab("shelf");
				break;
			case "hud":
				if (P.isLevel(ev.kind) ? store.settings.levels === "windows" : store.settings.hud === false) return;
				if (P.isQuiet(store.settings)) return;
				store.hud = ev;
				store.hudUntil = Date.now() + P.HUD_MS;
				later("hud", P.HUD_MS, () => { store.hud = null; syncDisplay(); });
				syncDisplay();
				break;
			case "pointer":
				if (ev.inside) pointerIn(); else pointerOut();
				break;
			case "hotkey":
				$(ev.action === "allow" ? "#btnAllow" : "#btnDeny").click();
				break;
			case "settings":
				store.settings = Object.assign({}, store.settings, ev.value || {});
				if (B.isTauri && !localStorage.maestroSeen && !ui.welcomed) { ui.welcomed = true; store.onboardingOverlay = true; }
				applySettings();
				break;
			case "window":
				store.window = { state: ev.state, scale: ev.scale || 1, screen: ev.screen || { w: 1536, h: 864 }, notch: ev.notch || null };
				document.documentElement.classList.toggle("notch", !!ev.notch);
				document.documentElement.style.setProperty("--notch-h", (ev.notch ? ev.notch.h : 0) + "px");
				tellLevels();
				syncLoops();
				syncShape();
				break;
			case "update":
				if (ev.state !== store.update.state) store.updateOverlay = /^(available|downloading|ready|failed)$/.test(ev.state);
				store.update = { state: ev.state, version: ev.version, progress: ev.progress || 0 };
				syncDisplay();
				break;
			case "error":
				store.error = { text: ev.text, action: ev.action };
				store.errorDismissed = false;
				syncDisplay();
				break;
		}
	}
	/** Два тихих тона: вопрос — вверх, готово — вниз. */
	function chime(a, b) {
		if (store.settings.sounds === false || P.isQuiet(store.settings) || !B.isTauri || !window.AudioContext) return;
		const ac = new AudioContext();
		[a, b].forEach((hz, i) => {
			const o = ac.createOscillator(), g = ac.createGain(), at = ac.currentTime + 0.02 + i * 0.11;
			o.frequency.value = hz;
			g.gain.setValueAtTime(0, at);
			g.gain.linearRampToValueAtTime(0.06, at + 0.012);
			g.gain.exponentialRampToValueAtTime(0.0001, at + 0.28);
			o.connect(g).connect(ac.destination);
			o.start(at);
			o.stop(at + 0.3);
		});
		setTimeout(() => ac.close(), 700);
	}
	function announce(text, more) {
		if (P.isQuiet(store.settings)) return;
		chime(784, 587);
		showReady(text, more);
	}
	function showReady(text, more, tone) {
		if (!more) {
			$("#readyMark").className = "badge draw " + (tone || "ok");
			$("#readyMark").innerHTML = icon(tone === "err" ? "x" : "check");
			ui.readyW = Math.max(200, Math.min(520, 62 + textWidth(text)));
		}
		const ms = more ? P.CARD_MS : P.READY_MS;
		store.ready = Object.assign({ text }, more);
		store.readyUntil = Date.now() + ms;
		const hide = () => {
			// пока читают, карточка не уходит
			if (ui.pointingInside && ui.state === "ready") { store.readyUntil = Date.now() + 3000; later("ready", 2000, hide); return; }
			hideReady();
		};
		later("ready", ms, hide);
		syncDisplay();
	}

	/* ---------- мышь и клавиши ---------- */
	const SMALL = /^(idle|work|ready|hud)$/;
	function pointerIn() {
		if (ui.pointingInside) return;
		ui.pointingInside = true;
		cancel("out");
		if (ui.state === "ready" && store.ready && store.ready.agent) return;
		if (SMALL.test(ui.state)) later("in", 40, () => { if (ui.pointingInside && SMALL.test(ui.state)) setMode("hover"); });
	}
	function pointerOut() {
		ui.pointingInside = false;
		cancel("in");
		if (ui.mode === "hover") later("out", 250, () => { if (!ui.pointingInside && ui.mode === "hover") setMode("auto"); });
		// раскрытый остров сворачивается сам, если увёл мышь и ничего не печатаешь
		if (ui.mode === "open") later("out", 1500, () => {
			const el = document.activeElement;
			if (!ui.pointingInside && ui.mode === "open" && !ui.dropping && !(el && /INPUT|TEXTAREA/.test(el.tagName))) setMode("auto");
		});
	}
	// в программе вход и выход сообщает само окно: страница их видит не всегда, когда клики идут насквозь
	if (!B.isTauri) {
		island.addEventListener("pointerenter", pointerIn);
		island.addEventListener("pointerleave", pointerOut);
	}
	/** Раздел, ради которого человек нажал на свёрнутый остров. */
	function wantedTab() {
		if (running() || (P.countMeta(store).freshRun && ui.idleKind !== "both")) return "modes";
		return "home";
	}
	const setVolume = (tr, v) => cmd("media.volume", { id: tr.id, volume: Number(Math.max(0, Math.min(1, v)).toFixed(2)) });
	island.addEventListener("click", (e) => {
		const tr = activeTrack(), ctl = e.target.closest("[data-ctl]"), seek = e.target.closest(".seek");
		if (e.target.closest(".js-play")) { if (tr) cmd("media.toggle", { id: tr.id }); return; }
		if (ctl) { if (tr) cmd("media." + ctl.dataset.ctl, { id: tr.id }); return; }
		if (seek && tr) {
			const r = seek.getBoundingClientRect(), part = Math.max(0, Math.min(1, (e.clientX - r.left) / r.width));
			if (seek.id === "volBar") setVolume(tr, part);
			else if (tr.duration) cmd("media.seek", { id: tr.id, position: Math.round(part * tr.duration) });
			return;
		}
		if (ui.state === "question" || ui.state === "permission") { ui.askFocus = true; syncFocus(); return; }
		if (e.target.closest("button, input, textarea")) return;
		if (ui.state === "ready" && store.ready && store.ready.agent) { focusAgent(store.ready.agent); hideReady(); return; }
		if (ui.state === "verdict") openTab("modes");
		else if (SMALL.test(ui.state) || ui.state === "hover") openTab(wantedTab());
	});
	document.addEventListener("pointerdown", (e) => { if (ui.mode === "open" && !island.contains(e.target)) setMode("auto"); }, true);
	$$(".tab").forEach((b) => b.addEventListener("click", () => { ui.pick = null; ui.showHistory = false; openTab(b.dataset.tab); }));
	const on = (id, fn) => $("#" + id).addEventListener("click", fn);
	on("btnTimer", () => openTab("tools"));
	on("btnExpand", () => { cmd("openStudio", {}); setMode("auto"); });
	$("#say").addEventListener("submit", (e) => { e.preventDefault(); sendSay(); });
	$$("#clockSeg button").forEach((b) => b.addEventListener("click", () => { ui.clock = b.dataset.clock; showTimer(); }));
	// циферблат: колесо и стрелки — по минуте, мышью — сразу на нужное деление
	const dial = $("#dial"), free = () => ui.clock === "timer" && !store.timerEnd;
	dial.addEventListener("wheel", (e) => { if (!free()) return; e.preventDefault(); e.stopPropagation(); setMinutes(ui.minutes + (e.deltaY < 0 ? 1 : -1) * (e.shiftKey ? 5 : 1)); }, { passive: false });
	dial.addEventListener("keydown", (e) => { const d = { ArrowUp: 1, ArrowRight: 1, ArrowDown: -1, ArrowLeft: -1, PageUp: 5, PageDown: -5 }[e.key]; if (d && free()) { e.preventDefault(); e.stopPropagation(); setMinutes(ui.minutes + d); } });
	dial.addEventListener("pointerdown", (e) => {
		if (!free() || e.button !== 0) return;
		const r = dial.getBoundingClientRect(), turn = (m) => { const a = Math.atan2(m.clientX - r.left - r.width / 2, r.top + r.height / 2 - m.clientY) / Math.PI * 30; setMinutes((a + 60) % 60 || 60); };
		const off = () => { window.removeEventListener("pointermove", turn); window.removeEventListener("pointerup", off); };
		turn(e);
		window.addEventListener("pointermove", turn);
		window.addEventListener("pointerup", off);
	});
	on("btnNote", saveNote);
	on("awake", () => { ui.awake = !ui.awake; cmd("awake.set", { on: ui.awake }); renderTools(); });
	on("btnSettings", () => cmd("openSettings", {}));
	on("playerSwitch", () => {
		const list = store.media.players, at = list.indexOf(activeTrack());
		if (list.length > 1) cmd("media.select", { id: list[(at + 1) % list.length].id });
	});
	const currentAsk = (kind) => { const r = P.resolve(store); return r.state === kind ? r.item : null; };
	const decide = (decision, prefix) => () => {
		const a = currentAsk("permission");
		if (a) { cmd("ask.answer", { id: a.id, decision }); showLine(t(prefix, { p: a.project || "Claude" }), decision === "deny" ? "err" : "ok"); }
	};
	on("btnAllow", decide("allow", "allowedLine"));
	on("btnAlways", decide("always", "alwaysLine"));
	on("btnDeny", decide("deny", "deniedLine"));
	["btnPass", "btnQPass"].forEach((id) => on(id, () => {
		const a = currentAsk(id === "btnPass" ? "permission" : "question");
		if (a) cmd("ask.pass", { id: a.id });
	}));
	on("btnQSend", () => {
		const a = currentAsk("question"), q = a && (a.questions || [])[ui.qIdx];
		if (!q) return;
		const own = $("#qInput").value.trim(), sel = ui.qSelected[ui.qIdx] || [];
		if (own || sel.length) advanceQuestion(a, q, own || sel.join(", "));
	});
	$("#qInput").addEventListener("input", syncSend);
	on("btnQBack", () => {
		const a = currentAsk("question");
		if (a && ui.qIdx > 0) { ui.qIdx--; renderQuestion(a); syncShape(); }
	});
	on("btnErrDismiss", () => { store.errorDismissed = store.errorAgentDismissed = true; syncDisplay(); });
	on("btnUpdateDismiss", () => { store.updateOverlay = false; syncDisplay(); });
	on("btnOnboardStart", () => {
		if (store.settings.claudeConnected === false) { cmd("claude.connect", {}); return; }
		store.onboardingOverlay = false;
		localStorage.maestroSeen = 1;
		syncDisplay();
	});
	window.addEventListener("keydown", (e) => {
		const el = e.target, side = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0, tr = activeTrack();
		if (el && el.tagName === "TEXTAREA") {
			if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); saveNote(); }
			if (e.key === "Escape") el.blur();
			return;
		}
		if (el && el.tagName === "INPUT") {
			if (e.key === "Enter" && el.id === "qInput") { e.preventDefault(); $("#btnQSend").click(); }
			if (e.key === "Escape") { el.blur(); if (el.id === "sayText") openSay(null); }
			return;
		}
		if (side && el.classList && el.classList.contains("seek")) {
			e.preventDefault();
			if (tr && el.id === "volBar") setVolume(tr, (tr.volume || 0) + side * 0.05);
			else if (tr && tr.duration) cmd("media.seek", { id: tr.id, position: Math.round(Math.max(0, Math.min(tr.duration, trackPosMs(tr) + side * 5000))) });
			return;
		}
		if (e.key === "Enter" && el === island && (SMALL.test(ui.state) || ui.state === "hover" || ui.state === "verdict")) {
			e.preventDefault();
			openTab(ui.state === "verdict" ? "modes" : wantedTab());
			$(".tab.active").focus();
			return;
		}
		if (e.key === "Escape") {
			if (store.onboardingOverlay) { store.onboardingOverlay = false; localStorage.maestroSeen = 1; }
			else if (store.updateOverlay) store.updateOverlay = false;
			else if (ui.state === "verdict") store.verdictUntil = 0;
			setMode("auto");
			return;
		}
		if (ui.state === "question" && /^[1-9]$/.test(e.key)) {
			const a = currentAsk("question"), q = a && (a.questions || [])[ui.qIdx], opt = q && q.options && q.options[Number(e.key) - 1];
			if (opt) { e.preventDefault(); pickOption(a, q, opt.label); }
			return;
		}
		if (ui.state === "open" && side && el && el.getAttribute && el.getAttribute("role") === "tab") {
			e.preventDefault();
			stepTab(side);
			$(".tab.active").focus();
			return;
		}
		if (e.key === " " && (ui.state === "hover" || ui.state === "open") && document.activeElement === document.body && tr) {
			e.preventDefault();
			cmd("media.toggle", { id: tr.id });
		}
	});
	function stepTab(side) {
		const order = TABS.filter((id) => !$(`.tab[data-tab="${id}"]`).hidden);
		openTab(order[(order.indexOf(ui.tab) + side + order.length) % order.length]);
	}
	island.addEventListener("dragover", (e) => e.preventDefault());
	island.addEventListener("drop", (e) => {
		e.preventDefault();
		const files = Array.from((e.dataTransfer && e.dataTransfer.files) || []);
		if (files.length) cmd("shelf.add", { paths: files.map((f) => f.path || f.name) });
	});
	island.addEventListener("wheel", (e) => {
		const tr = activeTrack(), row = e.target.closest(".mode-chips");
		if (row && row.scrollWidth > row.clientWidth && !e.deltaX) { row.scrollLeft += e.deltaY; e.preventDefault(); return; }
		// тачпад вбок: в раскрытом острове — другой раздел, в свёрнутом — другой трек
		if (Math.abs(e.deltaX) > 24 && Math.abs(e.deltaX) > 2 * Math.abs(e.deltaY)) {
			e.preventDefault();
			if (Date.now() < (ui.swipeAt || 0)) return;
			ui.swipeAt = Date.now() + 700;
			if (ui.state === "open") stepTab(e.deltaX > 0 ? 1 : -1);
			else if (tr) cmd(e.deltaX > 0 ? "media.next" : "media.prev", { id: tr.id });
			return;
		}
		if (ui.state === "idle" && e.deltaY > 0) { e.preventDefault(); openTab(wantedTab()); return; }
		if (!tr || !e.target.closest("#hoverPlayer, #playerCol")) return;
		e.preventDefault();
		setVolume(tr, (typeof tr.volume === "number" ? tr.volume : 0.5) + (e.deltaY < 0 ? 0.05 : -0.05));
	}, { passive: false });
	// щёлкнул по другому окну — остров сворачивается, как обычное меню
	if (B.isTauri) window.addEventListener("blur", () => { if (ui.mode === "open") setMode("auto"); });
	B.onEvent(onEvent);
	updateStaticLabels();
	applyShape();
	cmd("ready", {});
	// программа перезапустилась — таймер идёт дальше
	ui.minutes = Math.max(1, Math.min(60, Number(localStorage.maestroDial) || 25));
	if (Number(localStorage.maestroTimer) > Date.now()) setTimer(Number(localStorage.maestroTimer));
	window.__maestro = {
		get state() { return ui.state; },
		get idleKind() { return ui.idleKind; },
		get hoverKind() { return ui.hoverKind; },
		get skin() { return store.settings.skin; },
		get lang() { return lang(); },
		get tab() { return ui.tab; },
		get size() { return [curW, curH]; },
		get targetSize() { return [wSpring.target, hSpring.target]; },
		get store() { return store; },
		get commandHistory() { return B.getHistory(); },
		clearHistory: () => B.clearHistory(),
		setMode,
		setTab: (id) => { ui.tab = id; renderTabs(); renderRun(); if (id === "tools") renderTools(); syncDisplay(); },
		showVerdict: (ms) => { store.verdictUntil = Date.now() + ms; syncDisplay(); },
		setUpdateOverlay: (v) => { store.updateOverlay = !!v; syncDisplay(); },
		setOnboardingOverlay: (v) => { store.onboardingOverlay = !!v; syncDisplay(); },
		setTimer,
		setWatch,
		showLine,
		emit: (ev) => B.emitMock(ev),
		invoke: (name, args) => B.invoke(name, args),
		springsRunning: () => wSpring.isRunning() || hSpring.isRunning() || M.activeCount() > 0,
		jumpToTarget: () => {
			const [w, h] = targetSize(ui.state);
			document.getAnimations().forEach((a) => { if (a.effect && a.effect.getTiming().iterations !== Infinity) a.finish(); });
			wSpring.jumpTo(w);
			hSpring.jumpTo(h);
			rSpring.jumpTo(rSpring.target);
			studios.forEach(({ scene }) => { if (scene.timer) { scene.settle(); } });
	const to = slot(w);
			if (to) flySprings.forEach((sp, k) => sp.jumpTo(to[k]));
		},
		showReady,
	};
})();
