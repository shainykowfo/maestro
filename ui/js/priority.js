/* Maestro — правило приоритета: что главное сейчас.
	 Порядок: вопрос → разрешение → ошибка → итог режима → громкость (1,5 с) → готово → идёт режим → музыка → работающие агенты → таймер → непросмотренный итог → пусто. */
(function (root) {
	"use strict";
	var HUD_MS = 1500;
	var READY_MS = 3200;
	var CARD_MS = 9000;
	var VERDICT_MS = 25000;
	function pickMedia(media) {
		if (!media || !Array.isArray(media.players) || !media.players.length) return null;
		if (media.active) {
			for (var i = 0; i < media.players.length; i++) {
				if (media.players[i] && media.players[i].id === media.active) return media.players[i];
			}
		}
		for (var j = 0; j < media.players.length; j++) {
			if (media.players[j] && media.players[j].playing) return media.players[j];
		}
		return media.players[0] || null;
	}
	function countMeta(input) {
		var asks = Array.isArray(input.asks) ? input.asks : [];
		var now = typeof input.now === "number" ? input.now : Date.now();
		asks = asks.filter(function (a) { return a && !(a.expiresAt <= now); });
		var agents = Array.isArray(input.agents) ? input.agents : [];
		var track = pickMedia(input.media);
		var waitingCount = asks.length;
		var workingCount = 0;
		var errorCount = 0;
		var doneCount = 0;
		for (var i = 0; i < agents.length; i++) {
			var s = agents[i] && agents[i].state;
			if (s === "working") workingCount++;
			else if (s === "error") errorCount++;
			else if (s === "done") doneCount++;
			else if (s === "waiting" && !asks.length) waitingCount++;
		}
		var run = input.modes && input.modes.run;
		var hasUpdate = !!(input.update && (input.update.state === "available" || input.update.state === "ready" || input.update.state === "downloading"));
		return {
			waitingCount: waitingCount,
			workingCount: workingCount,
			errorCount: errorCount,
			doneCount: doneCount,
			hasMusic: !!(track && track.playing),
			hasTrack: !!track,
			hasUpdate: hasUpdate,
			/** Чем кончился режим, итог которого ещё не смотрели: "done" или "failed". */
			freshRun: run && !run.seen && (run.state === "done" || run.state === "failed") ? run.state : "",
			modeRunning: !!(run && run.state === "running"),
		};
	}
	function firstAsk(asks, kind, now) {
		if (!Array.isArray(asks)) return null;
		for (var i = 0; i < asks.length; i++) {
			var a = asks[i];
			if (!a || a.kind !== kind) continue;
			if (a.expiresAt && a.expiresAt > 0 && a.expiresAt <= now) continue;
			return a;
		}
		return null;
	}
	function firstAgent(agents, state) {
		if (!Array.isArray(agents)) return null;
		for (var i = 0; i < agents.length; i++) {
			if (agents[i] && agents[i].state === state) return agents[i];
		}
		return null;
	}
	function resolve(input) {
		input = input || {};
		var now = typeof input.now === "number" ? input.now : Date.now();
		var asks = Array.isArray(input.asks) ? input.asks : [];
		var agents = Array.isArray(input.agents) ? input.agents : [];
		var track = pickMedia(input.media);
		var run = input.modes && input.modes.run;
		var badge = countMeta(input);
		var question = firstAsk(asks, "question", now);
		if (question) {
			return { state: "question", idleKind: null, priority: 1, item: question, badge: badge };
		}
		var permission = firstAsk(asks, "permission", now);
		if (permission) {
			return { state: "permission", idleKind: null, priority: 2, item: permission, badge: badge };
		}
		if (input.error && input.error.text && !input.errorDismissed) {
			return { state: "error", idleKind: null, priority: 3, item: input.error, badge: badge };
		}
		var errAgent = !input.errorAgentDismissed ? firstAgent(agents, "error") : null;
		if (errAgent) {
			return { state: "error", idleKind: null, priority: 3, item: { text: errAgent.action || errAgent.title || errAgent.project, agent: errAgent }, badge: badge };
		}
		if (badge.freshRun && input.verdictUntil > now) {
			return { state: "verdict", idleKind: null, priority: 4, item: run, badge: badge };
		}
		if (input.hud && input.hudUntil > now) {
			return { state: "hud", idleKind: null, priority: 4, item: input.hud, badge: badge };
		}
		if (input.ready && input.readyUntil > now) {
			return { state: "ready", idleKind: null, priority: 5, item: input.ready, badge: badge };
		}
		if (run && run.state === "running") {
			return { state: "work", idleKind: null, priority: 6, item: run, badge: badge };
		}
		var playing = !!(track && track.playing);
		var working = badge.workingCount > 0 || badge.waitingCount > 0;
		if (playing && working) {
			return { state: "idle", idleKind: "both", priority: 7, item: track, badge: badge };
		}
		if (playing) {
			return { state: "idle", idleKind: "music", priority: 7, item: track, badge: badge };
		}
		if (working) {
			return { state: "idle", idleKind: "agents", priority: 8, item: firstAgent(agents, "working") || firstAgent(agents, "waiting"), badge: badge };
		}
		if (input.timerEnd > now || input.watchStart) return { state: "idle", idleKind: "timer", priority: 9, item: null, badge: badge };
		if (badge.freshRun) return { state: "idle", idleKind: "result", priority: 9, item: run, badge: badge };
		return { state: "idle", idleKind: "empty", priority: 9, item: null, badge: badge };
	}
	var isLevel = function (kind) { return /^(volume|mute|brightness)$/.test(kind); };
	/** Покажет ли остров громкость, если её изменить прямо сейчас. */
	function showsLevels(input) {
		var s = (input && input.settings) || {}, seen = !input.window || input.window.state !== "hidden";
		if (s.levels === "windows" || !seen || isQuiet(s)) return false;
		var probe = Object.assign({}, input, { hud: { kind: "volume" }, hudUntil: Infinity });
		return resolve(probe).state === "hud";
	}
	/** Тихие часы: ни звуков, ни всплывающих подсказок; вопросы и просьбы Claude показываем всегда. */
	function isQuiet(settings, date) {
		var min = function (v) { var m = /^(\d\d):(\d\d)$/.exec(v || ""); return m ? m[1] * 60 + +m[2] : -1; };
		var from = min(settings && settings.quietFrom), to = min(settings && settings.quietTo);
		if (from < 0 || to < 0 || from === to) return false;
		var d = date || new Date(), now = d.getHours() * 60 + d.getMinutes();
		return from < to ? now >= from && now < to : now >= from || now < to;
	}
	var api = { resolve: resolve, isQuiet: isQuiet, isLevel: isLevel, showsLevels: showsLevels, pickMedia: pickMedia, countMeta: countMeta, HUD_MS: HUD_MS, READY_MS: READY_MS, CARD_MS: CARD_MS, VERDICT_MS: VERDICT_MS };
	if (typeof module !== "undefined" && module.exports) module.exports = api;
	root.MaestroPriority = api;
})(typeof window !== "undefined" ? window : globalThis);
