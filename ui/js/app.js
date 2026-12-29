/* Maestro — главный контроллер острова. */
(function () {
	"use strict";
	const B = window.MaestroBridge, I = window.MaestroI18n, P = window.MaestroPriority;
	const C = window.MaestroColor, M = window.MaestroMotion, H = window.MaestroPeople, O = window.MaestroOffice;
	const $ = (s, r) => (r || document).querySelector(s);
	const $$ = (s, r) => Array.from((r || document).querySelectorAll(s));
	const island = $("#island"), ears = $("#ears"), fly = $("#flyCover");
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
		hud: null, hudUntil: 0, ready: null, readyUntil: 0, verdictUntil: 0, timerEnd: 0,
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
	let curW = 96, curH = 7;
	function sendShape(w, h, r) {
		const key = [w, h, r].map(Math.round).join("x");
		if (key === ui.lastShapeKey) return;
		ui.lastShapeKey = key;
		// по этой форме программа решает, где остров ловит мышь, а где клики проходят насквозь
		B.invoke("shape", { w: Math.round(w), h: Math.round(h), r: Math.round(r) });
	}
	function applyShape() {
		island.style.width = curW.toFixed(1) + "px";
		island.style.height = Math.max(4, curH).toFixed(1) + "px";
		ears.style.width = (curW + 20).toFixed(1) + "px";
	}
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
	const IDLE_W = { empty: 96, timer: 108, result: 176, music: 176 };
	function targetSize(st, onlyWidth) {
		const max = Math.min(680, (store.window.screen.w || 720) - 32);
		const tall = (w, sel, min, top) => [Math.min(w, max), onlyWidth ? 0 : measure(sel, min, top)];
		switch (st) {
			case "idle": return [ui.idleKind === "both" ? 144 + 30 * ui.crewN + (ui.crewWaits ? 54 : 0) : ui.idleKind === "agents" ? 158 + 30 * ui.crewN : IDLE_W[ui.idleKind] || 188, ui.idleKind === "empty" ? 7 : 36];
			case "hover": return ui.hoverKind === "player" ? [440, 124] : ui.hoverKind === "agents" ? [Math.min(500, max), 178] : tall(420, "#viewHover", 64, 190);
			case "hud": return [300, 38];
			case "ready": return store.ready && store.ready.agent ? tall(490, "#viewReady", 84, 150) : [Math.min(380, max), 38];
			case "work": return [Math.min(420, max), 38];
			case "permission": return tall(480, "#viewPermission", 112, 260);
			case "question": return tall(500, "#viewQuestion", 160, 400);
			case "verdict": return tall(480, "#viewVerdict", 112, 330);
			case "error": return tall(460, "#viewError", 54, 130);
			case "update": return tall(420, "#viewUpdate", 54, 130);
			case "onboarding": return tall(480, "#viewOnboarding", 62, 130);
			default: return [Math.min(700, max + 20), ui.tab === "home" ? 434 : 372];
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
		view.style.height = h + "px";
		later("clip", 200, () => clipWords(view));
		// у полоски в покое зона пошире, чтобы попадать с размаху
		const strip = ui.state === "idle" && ui.idleKind === "empty";
		sendShape(strip ? 170 : w, h, strip ? 0 : RADIUS[ui.state] || 28);
		wSpring.to(w);
		hSpring.to(h);
		flyTo(w);
	}
	/** Обложка одна на все виды: она не пропадает, а едет на своё место вместе с островом. */
	const BASE = 104, at = { x: 0, y: 7, s: 22, r: 6 };
	function placeCover() {
		fly.style.transform = `translate(${at.x.toFixed(2)}px, ${at.y.toFixed(2)}px) scale(${(at.s / BASE).toFixed(4)})`;
		fly.style.borderRadius = (at.r * BASE / Math.max(1, at.s)).toFixed(1) + "px";
	}
	const flySprings = ["x", "y", "s", "r"].map((k) => new M.Spring({ from: at[k], stiffness: 360, damping: 30, mass: 1, onUpdate: (v) => { at[k] = v; placeCover(); } }));
	function slot(w) {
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
		["toolTimer", "toolNote", "toolToday"].forEach((id) => { $("#" + id).textContent = t(id); });
		$("#awakeText").textContent = t("awake");
		$("#btnNote").textContent = t("noteSave");
		$("#note").placeholder = t("notePlaceholder");
		ui.timerShown = undefined;
		const text = { btnAlways: "always", btnAllow: "allow", btnDeny: "deny", btnPass: "pass", btnQSend: "send", btnQBack: "back", btnQPass: "pass",
			onboardTitle: "welcomeTitle", onboardSub: "welcomeSub", btnOnboardStart: "welcomeStart", noTrackSub: "noTrackSub" };
		for (const id in text) $("#" + id).textContent = t(text[id]);
		const label = (sel, key) => $$(sel).forEach((el) => { el.setAttribute("aria-label", t(key)); if (el.tagName === "BUTTON") el.title = t(key); });
		label("#btnSettings", "settings");
		label("#btnErrDismiss", "dismiss");
		label("#btnUpdateDismiss", "dismiss");
		label("#btnTimer", "toolTimer");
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
		const text = names(agentName(a), [a.title && a.project, (a.subagents ? "+" + a.subagents + " · " : "") + agentText(a)].filter(Boolean).join(" · "));
		text.title = agentName(a);
		body.append(personOf(a, 38), text);
		if (full) {
			row.append(body);
			const acts = node("div", "item-acts");
			acts.append(iconButton("folder", t("openFolder"), () => cmd("agent.folder", { session: a.id })), iconButton("x", t("hideAgent"), () => cmd("agent.hide", { session: a.id })));
			row.append(node("span", "time", I.fmtAgo(lang(), a.since)), acts);
		} else {
			row.append(node("span", "time", I.fmtAgo(lang(), a.since)));
			row.addEventListener("click", (e) => { e.stopPropagation(); focusAgent(a); });
		}
		return row;
	}
	/* ---------- студия: у каждого чата свой стол ---------- */
	const studios = [["#studio", "#studioTags", () => ui.state === "open" && ui.tab === "home"], ["#hoverStudio", "#hoverTags", () => ui.state === "hover" && ui.hoverKind === "agents"]].map(([host, tags, on]) => {
		const el = $(host), scene = new O.Office(el), box = $(tags);
		el.append(box);
		scene.onSeats = (list) => box.replaceChildren(...list.map((p) => {
			const a = store.agents.find((g) => g.id === p.id), tag = button("tag is-" + (a ? a.state : "idle"), undefined, () => a && focusAgent(a));
			tag.append(node("span", "ellipsis", a ? agentName(a) : ""));
			tag.style.left = p.x + "px";
			tag.style.top = p.y + "px";
			tag.classList.toggle("on-hover", p.sofa);
			tag.dataset.id = p.id;
			tag.title = a ? agentName(a) + " · " + agentText(a) : "";
			return tag;
		}));
		const point = (id) => {
			if (scene.hover === id) return;
			scene.hover = id;
			$$(".tag", box).forEach((x) => x.classList.toggle("on", x.dataset.id === id));
			el.style.cursor = id ? "pointer" : "";
		};
		const at = (e) => { const r = el.getBoundingClientRect(); return scene.hit(e.clientX - r.left, e.clientY - r.top); };
		el.addEventListener("pointermove", (e) => { const tag = e.target.closest(".tag"); point(tag ? tag.dataset.id : at(e)); });
		el.addEventListener("pointerleave", () => point(null));
		el.addEventListener("click", (e) => { const a = store.agents.find((g) => g.id === at(e)); if (a) { e.stopPropagation(); focusAgent(a); } });
		return { scene, on };
	});
	function syncStudios() {
		const lim = store.limits || {}, used = (l) => (l && typeof l.used === "number" ? l.used : undefined), tr = activeTrack();
		studios.forEach(({ scene, on }) => {
			if (!on() || store.window.state === "hidden") { scene.stop(); return; }
			scene.still = M.isReduced();
			scene.set(agents().map((a) => ({ id: a.id, pose: poseOf(a), helpers: a.state === "working" ? a.subagents || 0 : 0 })), { five: used(lim.fiveHour), week: used(lim.week), music: !!(tr && tr.playing) });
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
		if (list.length) all.replaceChildren(...list.map((a) => agentRow(a, true)));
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
			c.append(modeBadge(m, "mid solid"), node("div", "t-lg", m.name || m.id), node("div", "t-sm mode-about", m.about || t(m.access === "edit" ? "modeEditsSub" : "modeReadsSub")),
				node("div", "t-sm mono", [t(m.access === "edit" ? "modeEdits" : "modeReads"), t("upTo", { n: m.minutes || 15 }), m.lastRun && I.fmtDay(lang(), m.lastRun)].filter(Boolean).join(" · ")));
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
	function renderShelf() {
		const el = $("#shelfList");
		if (!store.shelf.length) { el.replaceChildren(emptyBlock("tray", "blue", t("noShelf"), t("noShelfSub"))); return; }
		el.replaceChildren(...store.shelf.map((f) => {
			const row = node("div", "item"), acts = node("div", "item-acts");
			let thumb;
			if (f.thumb) {
				thumb = node("img", "shelf-thumb");
				thumb.src = f.thumb;
				thumb.alt = "";
			} else thumb = badge(f.kind === "folder" ? "folder" : "file", "big blue");
			// тянуть можно всю строку: перетаскивание начинается, пока мышь зажата
			row.addEventListener("pointerdown", (e) => {
				if (e.button !== 0 || e.target.closest("button")) return;
				const x = e.clientX, y = e.clientY;
				const off = () => { window.removeEventListener("pointermove", mv); window.removeEventListener("pointerup", off); };
				const mv = (m) => {
					if (Math.hypot(m.clientX - x, m.clientY - y) < 5) return;
					off();
					cmd("shelf.dragOut", { id: f.id });
				};
				window.addEventListener("pointermove", mv);
				window.addEventListener("pointerup", off);
			});
			row.title = t("dragOut");
			acts.append(iconButton("copy", t("copyPath"), () => cmd("shelf.copyPath", { id: f.id })), iconButton("x", t("remove"), () => cmd("shelf.remove", { id: f.id })));
			row.append(thumb, names(f.name || f.path || "", [f.kind ? t("kind_" + f.kind) : "", I.fmtSize(f.size, lang())].filter(Boolean).join(" · ")), acts);
			return row;
		}));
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
		});
		$$(".pane").forEach((el) => el.classList.toggle("active", el.dataset.pane === ui.tab));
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
		if (mode !== "open") { ui.pick = null; ui.showHistory = false; }
		syncDisplay();
	}

	/* ---------- таймер ---------- */
	const timerText = () => I.fmtTime(Math.max(0, Math.ceil((store.timerEnd - Date.now()) / 1000)));
	function setTimer(end) {
		store.timerEnd = end;
		localStorage.maestroTimer = end;
		clearInterval(ui.timerTick);
		if (end) ui.timerTick = setInterval(() => {
			if (Date.now() < store.timerEnd) { showTimer(); return; }
			setTimer(0);
			chime(880, 1175);
			showReady(t("timerDone"));
		}, 1000);
		showTimer();
		syncDisplay();
	}
	function showTimer() {
		const on = !!store.timerEnd, chip = $("#btnTimer");
		$("span", chip).textContent = on ? timerText() : "";
		chip.hidden = !on;
		$("#dial").textContent = on ? timerText() : "00:00";
		$("#dial").classList.toggle("on", on);
		if (on !== ui.timerShown) { ui.timerShown = on; renderPresets(); }
		if (on && ui.state === "idle" && ui.idleKind === "timer") $("#idleLabel").textContent = timerText();
	}
	function renderPresets() {
		$("#presets").replaceChildren(...(store.timerEnd
			? [button("btn btn-ghost", t("plusMin", { n: 5 }), () => setTimer(store.timerEnd + 300000)), button("btn btn-ghost", t("timerStop"), () => setTimer(0))]
			: [5, 15, 25, 50].map((n) => button("btn btn-ghost", t("nMin", { n }), () => setTimer(Date.now() + n * 60000)))));
	}

	/* ---------- инструменты: заметка, день, не засыпать, нагрузка ---------- */
	const dayKey = (d) => [d.getFullYear(), d.getMonth() + 1, d.getDate()].map((n) => String(n).padStart(2, "0")).join("-");
	const days = () => { try { return JSON.parse(localStorage.maestroDays || "{}"); } catch (e) { return {}; } };
	/** Чат закончил ответ: +1 к сегодняшнему дню и время работы. */
	function countDone(took) {
		const all = days(), key = dayKey(new Date()), now = all[key] || [0, 0];
		all[key] = [now[0] + 1, now[1] + Math.min(took || 0, 6 * 3600000)];
		Object.keys(all).sort().slice(0, -31).forEach((k) => delete all[k]);
		localStorage.maestroDays = JSON.stringify(all);
		if (ui.state === "open" && ui.tab === "tools") renderTools();
	}
	function renderTools() {
		const all = days(), week = [6, 5, 4, 3, 2, 1, 0].map((n) => { const d = new Date(); d.setDate(d.getDate() - n); return [d, all[dayKey(d)] || [0, 0]]; });
		const top = Math.max(1, ...week.map((w) => w[1][0])), now = week[6][1];
		$("#today").replaceChildren(node("b", "", String(now[0])), node("span", "t-sm", t("answers") + (now[1] > 59000 ? " · " + I.fmtLeft(lang(), Date.now() + now[1]) : "")));
		$("#weekBars").replaceChildren(...week.map(([d, v], i) => {
			const el = node("span", i === 6 ? "now" : ""), bar = node("i");
			bar.style.height = Math.max(3, Math.round(30 * v[0] / top)) + "px";
			el.title = String(v[0]);
			el.append(bar, node("em", "", d.toLocaleDateString(lang() === "ru" ? "ru-RU" : "en-GB", { weekday: "narrow" })));
			return el;
		}));
		$("#awake").setAttribute("aria-checked", String(!!ui.awake));
		renderPresets();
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
	function renderIdle(res) {
		const kind = ui.idleKind, n = res.badge, tr = activeTrack();
		const music = kind === "music" || kind === "both";
		const mark = $("#idleMark"), label = $("#idleLabel"), crew = agents().filter((a) => a.state === "working" || a.state === "waiting").slice(0, 3);
		$("#idleThumb").hidden = !music || !(tr && tr.cover);
		mark.hidden = kind !== "timer" && kind !== "result" && !(music && !(tr && tr.cover));
		mark.className = "badge " + (kind === "timer" ? "wait" : kind === "result" ? (n.freshRun === "done" ? "ok" : "err") : "");
		mark.innerHTML = icon(kind === "timer" ? "clock" : kind === "result" ? (n.freshRun === "done" ? "check" : "alert") : "note");
		label.hidden = music && !n.waitingCount;
		island.classList.toggle("asks", n.waitingCount > 0);
		label.classList.toggle("wait", n.waitingCount > 0);
		label.textContent = kind === "timer" ? timerText() : kind === "result" ? t("resultReady") : n.waitingCount ? t(music ? "waitShort" : "waiting") : t("workingN", { n: n.workingCount || 1 });
		$("#idleBars").hidden = !music;
		const five = store.limits && store.limits.fiveHour, lim = $("#idleLimit");
		lim.hidden = (kind !== "agents" && kind !== "both") || !five || typeof five.used !== "number";
		if (!lim.hidden) { lim.className = "idle-limit " + (five.used >= 90 ? "err" : five.used >= 70 ? "wait" : ""); lim.firstChild.style.width = Math.min(100, five.used) + "%"; }
		// перерисовываем человечков только при смене состава: иначе они дёргаются на каждом событии
		ui.crewN = Math.max(1, crew.length);
		ui.crewWaits = n.waitingCount > 0;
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
	const HUD = { volume: ["vol", "volumeLabel"], mute: ["mute", "muteLabel"], mic: ["mic", "micLabel"], battery: ["battery", "batteryLabel"], device: ["headphones", "deviceLabel"], track: ["note", "volumeLabel"] };
	function renderHud(hud) {
		const look = HUD[hud.kind] || HUD.volume, v = Math.round(Math.max(0, Math.min(1, Number(hud.value) || 0)) * 100), plain = hud.kind === "device" || hud.kind === "track";
		$("#hudUse").setAttribute("href", "#i-" + look[0]);
		$("#hudLabel").textContent = hud.text || t(look[1]);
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
		if (next === "idle") renderIdle(res);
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
		syncFocus();
		syncLoops();
		syncShape();
		syncStudios();
	}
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
				store.agents.forEach((g) => {
					if (g.state === "working" && was[g.id] !== "working" && was[g.id] !== "waiting") ui.startedAt[g.id] = g.since || Date.now();
					if (g.state === "done" && (was[g.id] === "working" || was[g.id] === "waiting")) {
						const took = ui.startedAt[g.id] ? Date.now() - ui.startedAt[g.id] : 0;
						countDone(took);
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
				break;
			case "shelf":
				store.shelf = ev.list || [];
				renderShelf();
				renderTabs();
				break;
			case "hud":
				if (store.settings.hud === false || P.isQuiet(store.settings)) return;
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
				applySettings();
				break;
			case "window":
				store.window = { state: ev.state, scale: ev.scale || 1, screen: ev.screen || { w: 1536, h: 864 } };
				syncLoops();
				syncShape();
				break;
			case "update":
				if (ev.state !== store.update.state) store.updateOverlay = ev.state !== "none";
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
	function showReady(text, more) {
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
			if (!ui.pointingInside && ui.mode === "open" && !(el && /INPUT|TEXTAREA/.test(el.tagName))) setMode("auto");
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
		if (a) { cmd("ask.answer", { id: a.id, decision }); showReady(t(prefix) + " " + (a.project || "Claude")); }
	};
	on("btnAllow", decide("allow", "allowedPrefix"));
	on("btnAlways", decide("always", "allowedPrefix"));
	on("btnDeny", decide("deny", "deniedPrefix"));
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
	on("btnOnboardStart", () => { store.onboardingOverlay = false; localStorage.maestroSeen = 1; syncDisplay(); });
	window.addEventListener("keydown", (e) => {
		const el = e.target, side = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0, tr = activeTrack();
		if (el && el.tagName === "TEXTAREA") {
			if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); saveNote(); }
			if (e.key === "Escape") el.blur();
			return;
		}
		if (el && el.tagName === "INPUT") {
			if (e.key === "Enter") { e.preventDefault(); $("#btnQSend").click(); }
			if (e.key === "Escape") el.blur();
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
			if (store.onboardingOverlay) store.onboardingOverlay = false;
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
		emit: (ev) => B.emitMock(ev),
		invoke: (name, args) => B.invoke(name, args),
		springsRunning: () => wSpring.isRunning() || hSpring.isRunning() || M.activeCount() > 0,
		jumpToTarget: () => {
			const [w, h] = targetSize(ui.state);
			wSpring.jumpTo(w);
			hSpring.jumpTo(h);
			studios.forEach(({ scene }) => { if (scene.timer) { scene.settle(); } });
	const to = slot(w);
			if (to) flySprings.forEach((sp, k) => sp.jumpTo(to[k]));
		},
		showReady,
	};
})();
