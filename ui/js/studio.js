/* Maestro — большое окно: та же студия, карточки чатов и итог дня. */
(function () {
	"use strict";
	const B = window.MaestroBridge, I = window.MaestroI18n, S = window.MaestroStats, O = window.MaestroOffice;
	const $ = (s) => document.querySelector(s);
	const store = { settings: {}, agents: [], asks: [], limits: null, music: false, got: false };
	const cards = new Map(), ORDER = { waiting: 0, error: 1, working: 2, done: 3, idle: 4 };
	const lang = () => (store.settings.language === "en" ? "en" : "ru"), t = (k, v) => I.t(lang(), k, v), locale = () => (lang() === "ru" ? "ru-RU" : "en-GB");
	const node = (tag, cls, text) => { const el = document.createElement(tag); if (cls) el.className = cls; if (text !== undefined) el.textContent = text; return el; };
	const button = (cls, text, on) => { const b = node("button", cls, text); b.type = "button"; b.addEventListener("click", (e) => { e.stopPropagation(); on(b); }); return b; };
	const name = (a) => a.title || a.project || a.id, active = (a) => a.state === "working" || a.state === "waiting";
	const list = () => store.agents.slice().sort((a, b) => (ORDER[a.state] ?? 4) - (ORDER[b.state] ?? 4));
	const words = (a) => (a.words ? t("wordsWait") : active(a) || a.state === "error" ? a.action || t(a.state) : a.lastMessage || t(a.state || "idle"));
	const long = (ms) => I.fmtSpan(lang(), ms), still = () => store.settings.reducedMotion === "on" || (store.settings.reducedMotion !== "off" && matchMedia("(prefers-reduced-motion: reduce)").matches);
	const poseOf = (a) => ({ working: "working", waiting: "waiting", error: "error", done: "done" }[a.state] || "idle");
	const portrait = (id, pose, size) => { const w = node("span", "who"); w.append(O.person(id, pose, size)); return w; };

	const scene = O.mount($("#scene"), $("#tags"), {
		who: (id) => store.agents.find((a) => a.id === id), name, about: (a) => name(a) + " · " + words(a),
		pick: (a) => { const c = cards.get(a.id); if (!c) return; c.el.scrollIntoView({ block: "nearest", inline: "nearest", behavior: still() ? "auto" : "smooth" }); c.el.classList.add("flash"); setTimeout(() => c.el.classList.remove("flash"), 700); },
		tip: (a, ms) => t("catWaits", { t: I.fmtSpan(lang(), ms) }), labelMax: 150,
	});
	function drawScene() {
		if (document.hidden) { scene.stop(); return; }
		const lim = store.limits || {}, used = (l) => (l && typeof l.used === "number" ? l.used : undefined);
		scene.still = still();
		scene.set(list().map((a) => ({ id: a.id, pose: poseOf(a), helpers: a.state === "working" ? a.subagents || 0 : 0, waitingSince: a.waiting_since || (a.state === "waiting" ? a.since || 0 : 0) })), { five: used(lim.fiveHour), week: used(lim.week), music: store.music });
		scene.start();
	}

	/** Карточка живёт, пока живёт чат: меняются только слова, поэтому письмо в поле не пропадает. */
	function card(a) {
		const c = { el: node("article", "card"), title: node("div", "card-title"), sub: node("div", "card-sub ellipsis"), now: node("div", "now"), plan: node("div", "plan"), planNow: node("div", "plan-now ellipsis"), acts: node("div", "acts") };
		const top = node("div", "card-top"), names = node("div", "card-names");
		names.append(c.title, c.sub);
		top.append(c.who = portrait(a.id, poseOf(a), 40), names);
		c.el.append(top, c.now, c.plan, c.planNow, c.acts);
		return c;
	}
	const under = (a) => [a.title && a.project, a.subagents ? "+" + a.subagents : "", I.fmtAgo(lang(), a.since)].filter(Boolean).join(" · ");
	function fill(c, a) {
		const ask = store.asks.find((x) => x.session === a.id), qs = (ask && ask.questions) || [], one = qs.length === 1 && !qs[0].multiSelect && (qs[0].options || []).length <= 4 ? qs[0] : null;
		c.el.className = "card is-" + a.state + (c.el.classList.contains("flash") ? " flash" : "");
		if (c.pose !== a.state) { c.pose = a.state; const w = portrait(a.id, poseOf(a), 40); c.who.replaceWith(w); c.who = w; }
		c.title.textContent = c.title.title = name(a);
		c.sub.textContent = under(a);
		c.now.textContent = c.now.title = qs.length ? qs[0].question || words(a) : ask && ask.text ? ask.text : words(a);
		const p = a.plan && a.plan.total > 1 ? a.plan : null, n = p ? Math.min(20, p.total) : 0, done = p ? Math.round(p.done / p.total * n) : 0;
		c.plan.hidden = c.planNow.hidden = !p;
		if (p) {
			if (c.plan.children.length !== n) c.plan.replaceChildren(...Array.from({ length: n }, () => node("i")));
			[...c.plan.children].forEach((el, i) => { el.className = i < done ? "ok" : i === done && a.state === "working" ? "at" : ""; });
			c.planNow.textContent = t("planOf", { d: p.done, n: p.total }) + (p.now ? " · " + p.now : "");
		}
		const key = [a.state, ask && ask.id, c.writing, lang()].join();
		if (key === c.key) return;
		c.key = key;
		const open = button("btn", t("openChat"), () => B.invoke("agent.focus", { session: a.id }));
		if (one) {
			// вопрос с одним выбором: ответы прямо в карточке
			const box = node("div", "opts");
			box.append(...one.options.map((o) => { const b = button("btn", undefined, () => B.invoke("ask.reply", { id: ask.id, answers: { [one.question || one.header || "0"]: o.label } })); b.append(node("span", "ellipsis", o.label)); b.title = o.description || o.label; return b; }));
			c.acts.replaceChildren(box);
		} else if (ask && !qs.length) {
			const say = (decision) => () => B.invoke("ask.answer", { id: ask.id, decision });
			c.acts.replaceChildren(button("btn " + (ask.danger ? "btn-danger" : "btn-solid"), t("allow"), say("allow")), button("btn", t("deny"), say("deny")), button("btn btn-text end", t("openChat"), () => B.invoke("agent.focus", { session: a.id })));
		} else if (c.writing && active(a)) {
			const form = node("form", "say"), input = node("input"), send = node("button");
			input.placeholder = t("sayTo", { n: name(a) });
			input.maxLength = 4000;
			send.type = "submit";
			send.setAttribute("aria-label", t("say"));
			send.innerHTML = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round"><path d="M12 19V5.500M6 11.500l6-6 6 6"/></svg>';
			form.append(input, send);
			const shut = () => { c.writing = false; fill(c, store.agents.find((x) => x.id === a.id) || a); };
			form.addEventListener("submit", (e) => { e.preventDefault(); const text = input.value.trim(); if (text) B.invoke("agent.say", { session: a.id, text }).then((r) => { if (r && r.ok !== false) shut(); }); });
			input.addEventListener("keydown", (e) => { if (e.key === "Escape") shut(); });
			input.addEventListener("blur", () => setTimeout(() => { if (c.writing && !input.value.trim() && !form.contains(document.activeElement)) shut(); }, 150));
			c.acts.replaceChildren(form);
			form.style.flex = "1";
			input.focus();
		} else {
			c.writing = false;
			c.acts.replaceChildren(...(active(a) ? [button("btn", t("say"), () => { c.writing = true; fill(c, a); }), open] : [open, button("btn btn-text end", t("remove"), () => { c.el.classList.add("gone"); setTimeout(() => B.invoke("agent.hide", { session: a.id }), still() ? 0 : 150); })]));
		}
	}
	function drawCards() {
		const all = list(), host = $("#cards"), ids = new Set(all.map((a) => a.id));
		for (const [id, c] of cards) if (!ids.has(id)) { c.el.remove(); cards.delete(id); }
		all.forEach((a, i) => {
			let c = cards.get(a.id);
			if (!c) cards.set(a.id, c = card(a));
			fill(c, a);
			if (host.children[i] !== c.el) { const busy = c.el.contains(document.activeElement); if (!busy) host.insertBefore(c.el, host.children[i] || null); }
		});
		host.querySelectorAll(".empty").forEach((e) => e.remove());
		if (!all.length && store.got) { const e = node("div", "empty"); e.append(node("b", "", t("stEmpty")), node("span", "", t("stEmptySub"))); host.append(e); }
		edge();
	}

	// лента карточек: колесо листает вбок, справа тень, пока есть куда
	const strip = $("#cards"), edge = () => strip.classList.toggle("more", strip.scrollWidth - strip.clientWidth - strip.scrollLeft > 8);
	strip.addEventListener("scroll", edge, { passive: true });
	strip.addEventListener("wheel", (e) => { if (strip.scrollWidth <= strip.clientWidth || Math.abs(e.deltaX) > Math.abs(e.deltaY)) return; e.preventDefault(); strip.scrollBy({ left: e.deltaY, behavior: still() ? "auto" : "smooth" }); }, { passive: false });

	function drawDay() {
		const [n, ms] = S.today(), hours = S.hours(), top = Math.max(20, ...hours), h = new Date().getHours();
		$("#dayN").textContent = n;
		$("#dayT").textContent = I.form(lang(), n, "stAnswers") + (ms > 59000 ? " · " + t("stWork", { t: long(ms) }) : "");
		if ($("#hours").children.length !== 24) $("#hours").replaceChildren(...hours.map(() => node("i")));
		[...$("#hours").children].forEach((el, i) => { el.style.height = Math.max(5, hours[i] / top * 100) + "%"; el.className = hours[i] >= .5 ? "on" : ""; el.title = i + ":00" + (hours[i] >= .5 ? " · " + long(hours[i] * 60000) : ""); el.style.opacity = i > h ? ".45" : ""; });
		const week = S.week(), most = Math.max(1, ...week.map((w) => w[1][0]));
		$("#week").replaceChildren(...week.map(([d, v], i) => { const el = node("span", i === 6 ? "today" : ""), bar = node("i"); bar.style.height = Math.max(4, Math.round(44 * v[0] / most)) + "px"; el.title = v[0] + " " + I.form(lang(), v[0], "stAnswers"); el.append(bar, d.toLocaleDateString(locale(), { weekday: "short" })); return el; }));
		const pr = S.projects().slice(0, innerHeight < 800 ? 3 : 5), max = pr.length ? pr[0][1] || 1 : 1;
		$("#projectsTile").hidden = !pr.length;
		$("#projects").replaceChildren(...pr.map(([p, took, count]) => { const el = node("div", "project"), row = node("div"), bar = node("div", "bar"), fillEl = node("i"); fillEl.style.width = Math.max(3, took / max * 100) + "%"; bar.append(fillEl); row.append(node("span", "ellipsis", p), node("span", "", took > 59000 ? long(took) : String(count))); el.append(row, bar); return el; }));
		const done = S.list().slice(0, 12);
		$("#done").replaceChildren(...(done.length ? done.map((x) => {
			const a = store.agents.find((g) => g.id === x.id), row = node("div", "done-row"), text = node("div"), title = node("div", "ellipsis", a ? name(a) : x.project || t("done"));
			title.title = title.textContent;
			text.append(title, node("small", "", [new Date(x.at).toLocaleTimeString(locale(), { hour: "2-digit", minute: "2-digit" }), x.took > 59000 && long(x.took), a && a.title && x.project].filter(Boolean).join(" · ")));
			row.append(portrait(x.id, "done", 28), text);
			return row;
		}) : [node("div", "quiet", t("stDoneNone"))]));
	}
	function drawLimits() {
		const lim = store.limits || {}, rows = [["fiveHour", "lim5h"], ["week", "limWeek"]].filter(([k]) => lim[k] && typeof lim[k].used === "number");
		$("#limitsTile").hidden = !rows.length;
		$("#limits").replaceChildren(...rows.map(([k, label]) => { const u = Math.round(lim[k].used), el = node("div", "lim"), bar = node("div", "bar"), f = node("i"); f.style.width = Math.min(100, u) + "%"; if (u >= 90) f.style.background = "var(--red)"; else if (u >= 70) f.style.background = "var(--amber)"; bar.append(f); el.append(node("span", "", t(label)), bar, node("b", "", u + "%")); if (lim[k].resetsAt) el.title = t("resetsIn", { t: I.fmtLeft(lang(), lim[k].resetsAt) }); return el; }));
	}
	function drawAll() {
		document.documentElement.lang = lang();
		[["#lDay", "toolToday"], ["#lWeek", "stWeek"], ["#lProjects", "stProjects"], ["#lDone", "stDone"]].forEach(([s, k]) => { $(s).textContent = t(k); });
		drawCards(); drawDay(); drawLimits(); drawScene();
	}
	B.onEvent((ev) => {
		if (ev.type === "settings") { store.settings = Object.assign({}, store.settings, ev.value || {}); drawAll(); }
		else if (ev.type === "agents") { store.got = true; store.agents = ev.list || []; O.setLooks(store.agents); drawCards(); drawScene(); drawDay(); }
		else if (ev.type === "ask") { store.asks = ev.list || []; drawCards(); }
		else if (ev.type === "limits") { store.limits = ev; drawLimits(); drawScene(); }
		else if (ev.type === "media") { const p = (ev.players || []).find((x) => x.id === ev.active); const on = !!(p && p.playing); if (on !== store.music) { store.music = on; drawScene(); } }
	});
	// счёт дня ведёт остров, окно только читает
	window.addEventListener("storage", (e) => { if (e.key === "maestroLog") drawDay(); });
	document.addEventListener("visibilitychange", drawScene);
	new ResizeObserver(() => { if (store.got) drawScene(); edge(); }).observe($("#scene"));
	setInterval(() => { if (!document.hidden) { for (const a of store.agents) { const c = cards.get(a.id); if (c) c.sub.textContent = under(a); } } }, 15000);
	setInterval(() => { if (!document.hidden) { drawDay(); drawScene(); } }, 300000);
	B.invoke("ready", {});
	window.__studio = { store, scene, drawAll };
})();
