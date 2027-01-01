/* Окно настроек. */
(function () {
	"use strict";
	var B = window.MaestroBridge;
	var I = window.MaestroI18n;
	var $ = function (s, r) { return (r || document).querySelector(s); };
	var $$ = function (s, r) { return Array.prototype.slice.call((r || document).querySelectorAll(s)); };
	var settings = {};
	var updateInfo = { state: "none" }, asked = false;
	var claudePreview = "";
	var section = (location.hash || "").slice(1) || "general";
	var listeningKey = null;
	var savedTimer = 0;
	var lang = function () { return I.getLang(settings.language); };
	var t = function (k, v) { return I.t(lang(), k, v); };
	function flashSaved(err) {
		var el = $("#savedBadge");
		if (!el) return;
		el.textContent = err || t("sSaved");
		el.hidden = false;
		if (savedTimer) clearTimeout(savedTimer);
		savedTimer = setTimeout(function () { el.hidden = true; }, 1400);
	}
	function done(r) {
		if (r && r.ok === false) { flashSaved(r.error); } else flashSaved();
	}
	function setSetting(key, value) {
		settings[key] = value;
		B.invoke("settings.set", { key: key, value: value }).then(done);
		render();
	}
	function rowEl(title, control, sub) {
		var r = document.createElement("div");
		r.className = "row";
		var l = document.createElement("div");
		l.className = "row-label";
		var tt = document.createElement("div");
		tt.className = "row-title";
		tt.textContent = title;
		l.appendChild(tt);
		if (sub) {
			var ss = document.createElement("div");
			ss.className = "row-sub";
			ss.textContent = sub;
			l.appendChild(ss);
		}
		r.appendChild(l);
		if (control) { control.setAttribute("aria-label", title); r.appendChild(control); }
		return r;
	}
	function toggleEl(key) { return switchEl(!!settings[key], function (on) { setSetting(key, on); }); }
	function switchEl(on, change) {
		var b = document.createElement("button");
		b.type = "button";
		b.className = "toggle";
		b.setAttribute("role", "switch");
		b.setAttribute("aria-checked", on ? "true" : "false");
		b.innerHTML = '<span class="toggle-track"><span class="toggle-thumb"></span></span>';
		b.addEventListener("click", function () { change(!on); });
		return b;
	}
	function segEl(key, options) {
		var g = document.createElement("div");
		g.className = "seg";
		options.forEach(function (opt) {
			var b = document.createElement("button");
			b.type = "button";
			b.textContent = opt.label;
			b.className = settings[key] === opt.value ? "active" : "";
			b.addEventListener("click", function () { setSetting(key, opt.value); });
			g.appendChild(b);
		});
		return g;
	}
	function inputEl(key, type, wide) {
		var inp = document.createElement("input");
		inp.type = type || "text";
		inp.className = "inp" + (wide ? " inp-wide" : "");
		inp.value = settings[key] || "";
		inp.addEventListener("change", function () { setSetting(key, inp.value); });
		return inp;
	}
	function keyBtn(key) {
		var b = document.createElement("button");
		b.type = "button";
		b.className = "btn btn-key" + (listeningKey === key ? " listening" : "");
		b.textContent = listeningKey === key ? t("sPressKey") : (settings[key] || "—");
		b.addEventListener("click", function () {
			listeningKey = listeningKey === key ? null : key;
			render();
		});
		return b;
	}
	var MAC = /^Mac/.test(navigator.platform);
	// громкость и яркость на Mac показывает сама система
	if (MAC) $('.nav[data-sec="levels"]').hidden = true;
	function formatShortcut(e) {
		var parts = [];
		if (e.ctrlKey) parts.push("Ctrl");
		if (e.altKey) parts.push("Alt");
		if (e.shiftKey) parts.push("Shift");
		if (e.metaKey) parts.push(MAC ? "Cmd" : "Win");
		var k = /^(Key|Digit)/.test(e.code) ? e.code.slice(-1) : e.key;
		if (["Control", "Alt", "Shift", "Meta"].indexOf(k) >= 0) return null;
		parts.push(k.length === 1 ? k.toUpperCase() : k);
		return parts.join("+");
	}
	window.addEventListener("keydown", function (e) {
		if (!listeningKey) return;
		e.preventDefault();
		if (e.key === "Escape") { listeningKey = null; render(); return; }
		var combo = formatShortcut(e);
		if (!combo) return;
		var k = listeningKey;
		listeningKey = null;
		setSetting(k, combo);
	});
	/** Значки разделов: цвет и рисунок. */
	var NAV = {
		general: ["#8e8e93", '<circle cx="12" cy="12" r="3"/><path d="M12 3.5v3M12 17.5v3M3.5 12h3M17.5 12h3M6 6l2.1 2.1M15.9 15.9 18 18M18 6l-2.1 2.1M8.1 15.9 6 18"/>'],
		island: ["#3b9dff", '<rect x="3.5" y="6" width="17" height="12" rx="3"/><path d="M9 6v1.5a1.5 1.5 0 0 0 1.5 1.5h3A1.5 1.5 0 0 0 15 7.5V6"/>'],
		levels: ["#ff5f8f", '<path d="M4 10v4h3.5l4.5 4V6l-4.5 4H4z"/><path d="M15.5 9.5a3.5 3.5 0 0 1 0 5M18 7a7 7 0 0 1 0 10"/>'],
		claude: ["#e08362", '<path d="M12 4v16M4 12h16M6.3 6.3l11.4 11.4M17.7 6.3 6.3 17.7"/>'],
		modes: ["#8f7bff", '<path d="M12 3.5c.6 4.9 3.1 7.4 8 8-4.9.6-7.4 3.1-8 8-.6-4.9-3.1-7.4-8-8 4.9-.6 7.4-3.1 8-8z"/>'],
		keys: ["#ffb340", '<rect x="3" y="6.5" width="18" height="11" rx="2.5"/><path d="M7 10.5h.01M11 10.5h.01M15 10.5h.01M8 14h8"/>'],
		about: ["#30d158", '<circle cx="12" cy="12" r="8.5"/><path d="M12 11v5M12 8h.01"/>'],
	};
	var scene = null;
	$(".brand").prepend(window.MaestroPeople.person("maestro", "working", 34));
	function renderNav() {
		var map = {
			general: t("sGeneral"),
			island: t("sIsland"),
			levels: t("sLevels"),
			claude: t("sClaude"),
			modes: t("sModes"),
			keys: t("sKeys"),
			about: t("sAbout"),
		};
		$$(".nav").forEach(function (b) {
			var look = NAV[b.dataset.sec], pic = document.createElement("span");
			pic.className = "nav-icon";
			pic.style.background = look[0];
			pic.innerHTML = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' + look[1] + "</svg>";
			b.replaceChildren(pic, map[b.dataset.sec]);
			b.classList.toggle("active", b.dataset.sec === section);
		});
		document.title = t("sTitle");
		document.documentElement.lang = lang();
		var side = $(".side");
		if (side) side.setAttribute("aria-label", t("sSections"));
	}
	function render() {
		renderNav();
		var c = $("#content");
		c.innerHTML = "";
		var h = document.createElement("h1");
		h.className = "sec-title";
		var opts = function (key, pairs) { return segEl(key, pairs.map(function (p) { return { value: p[0], label: p[1] }; })); };
		var add = function (title, control) { c.appendChild(rowEl(t(title), control)); };
		var toggles = function (list) { list.forEach(function (p) { add(p[0], toggleEl(p[1])); }); };
		var card = document.createElement("div");
		card.className = "group";
		h.textContent = t("s" + section.charAt(0).toUpperCase() + section.slice(1));
		if (scene) scene.stop();
		c.append(h);
		if (section === "about" || section === "claude") {
			// студия и здесь: видно, кем управляет программа
			var banner = document.createElement("div"), O = window.MaestroOffice;
			banner.className = "banner";
			c.append(banner);
			scene = new O.Office(banner);
			scene.still = settings.reducedMotion === "on";
			scene.set([["atlas", "working", 1], ["nova", "waiting", 0], ["pixel", "working", 0], ["mika", "done", 0], ["ori", "done", 0]].map(function (p) { return { id: p[0], pose: p[1], helpers: p[2] }; }), { five: 38, week: 19 });
			requestAnimationFrame(function () { scene.start(); });
		}
		c.append(card);
		c = card;
		if (section === "general") {
			add("sLang", opts("language", [["ru", t("langRu")], ["en", t("langEn")]]));
			add("sReducedMotion", opts("reducedMotion", [["system", t("sSystem")], ["on", t("sOn")], ["off", t("sOff")]]));
			toggles([[MAC ? "sAutostartMac" : "sAutostart", "autostart"], ["sSounds", "sounds"]]);
		} else if (section === "island") {
			add("sSkin", opts("skin", [["black", t("sSkinBlack")], ["cover", t("sSkinCover")]]));
			add("sScreen", opts("screen", [["main", t("sScreenMain")], ["cursor", t("sScreenCursor")]]));
			toggles([["sHideFullscreen", "hideFullscreen"], ["sMusicToggle", "music"], ["sShelf", "shelf"]]);
			var quiet = document.createElement("div"), sep = document.createElement("span");
			quiet.className = "quiet";
			sep.textContent = "—";
			quiet.append(inputEl("quietFrom", "time"), sep, inputEl("quietTo", "time"));
			c.appendChild(rowEl(t("sQuietFrom") + " / " + t("sQuietTo"), quiet));
		} else if (section === "levels") {
			c.appendChild(rowEl(t("sLevelsOn"), switchEl(settings.levels !== "windows", function (on) { setSetting("levels", on ? "maestro" : "windows"); }), t("sLevelsSub")));
			toggles([["sHud", "hud"]]);
		} else if (section === "claude") {
			c.appendChild(rowEl(t("sAgentsToggle"), toggleEl("agents")));
			c.appendChild(rowEl(t("sHideInFront"), toggleEl("hideInFront"), t("sHideInFrontSub")));
			var status = document.createElement("span");
			status.className = "row-sub";
			status.textContent = settings.claudeConnected ? t("sClaudeConnected") : t("sClaudeDisconnected");
			c.appendChild(rowEl(t("sClaudeStatus"), status));
			var lbl = document.createElement("div");
			lbl.className = "row-sub";
			lbl.style.marginTop = "12px";
			lbl.textContent = t("sClaudePreview");
			c.appendChild(lbl);
			var pre = document.createElement("pre");
			pre.className = "preview-box";
			pre.textContent = claudePreview || "…";
			c.appendChild(pre);
			var acts = document.createElement("div");
			acts.className = "actions-row";
			var btnCon = document.createElement("button");
			btnCon.type = "button";
			btnCon.className = "btn " + (settings.claudeConnected ? "" : "btn-solid");
			btnCon.textContent = t("sClaudeConnect");
			btnCon.addEventListener("click", function () { B.invoke("claude.connect", {}).then(done); });
			var btnDis = document.createElement("button");
			btnDis.type = "button";
			btnDis.className = "btn";
			btnDis.textContent = t("sClaudeDisconnect");
			btnDis.addEventListener("click", function () { B.invoke("claude.disconnect", {}).then(done); });
			acts.appendChild(settings.claudeConnected ? btnDis : btnCon);
			c.appendChild(acts);
		} else if (section === "modes") {
			c.appendChild(rowEl(t("sModesOn"), toggleEl("modes"), t("sModesOnSub")));
			c.appendChild(rowEl(t("sOpenChat"), toggleEl("openChat"), t("sOpenChatSub")));
			add("sModesDir", inputEl("modesDir", "text", true));
			add("sBoardDir", inputEl("boardDir", "text", true));
			add("sNotesFile", inputEl("notesFile", "text", true));
		} else if (section === "keys") {
			["Toggle", "Allow", "Deny"].forEach(function (k) { add("sHotkey" + k, keyBtn("hotkey" + k)); });
		} else if (section === "about") {
			var ver = document.createElement("span");
			ver.className = "row-value";
			var app = window.__TAURI__ && window.__TAURI__.app;
			if (app && app.getVersion) app.getVersion().then(function (v) { ver.textContent = v; }, function () {});
			else ver.textContent = "0.4.1";
			c.appendChild(rowEl(t("sVersion"), ver, t("sLicense")));
			var st = updateInfo.state, fresh = st === "available" || st === "ready";
			var bChk = document.createElement("button");
			bChk.type = "button"; bChk.className = fresh ? "btn btn-solid" : "btn";
			bChk.disabled = st === "checking" || st === "downloading";
			bChk.textContent = st === "available" ? t("updateGet", { v: updateInfo.version }) : st === "ready" ? t("updateInstall") : t("updateCheck");
			bChk.addEventListener("click", function () { asked = true; B.invoke(fresh ? "update.install" : "update.check", {}); });
			var note = { checking: "updateLook", offline: "updateOffline", failed: "updateFailed", none: asked ? "updateLatest" : "updateHint", available: "updateAvail", ready: "updateReady", downloading: "updateDownloading" }[st] || "updateHint";
			c.appendChild(rowEl(t("sUpdates"), bChk, t(note, { v: updateInfo.version || "", p: Math.round((updateInfo.progress || 0) * 100) })));
			var acts2 = document.createElement("div");
			acts2.className = "actions-row";
			var bQuit = document.createElement("button");
			bQuit.type = "button"; bQuit.className = "btn";
			bQuit.textContent = t("sQuit");
			bQuit.addEventListener("click", function () { B.invoke("quit", {}); });
			acts2.appendChild(bQuit);
			c.appendChild(acts2);
		}
	}
	$$(".nav").forEach(function (b) {
		b.addEventListener("click", function () {
			section = b.dataset.sec;
			listeningKey = null;
			if (section === "claude" && !claudePreview) {
				B.invoke("claude.preview", {}).then(function (r) {
					claudePreview = (r && r.preview) || "";
					render();
				});
			}
			render();
		});
	});
	B.onEvent(function (ev) {
		if (ev.type === "settings" && ev.value) {
			settings = Object.assign({}, settings, ev.value);
			render();
		} else if (ev.type === "update") {
			updateInfo = ev;
			if (section === "about") render();
		}
	});
	B.invoke("ready", {});
	B.invoke("claude.preview", {}).then(function (r) {
		if (r && r.preview) claudePreview = r.preview;
		if (section === "claude") render();
	});
})();
