/* Maestro — человечки: у каждого сеанса Claude свой, и по нему видно, что происходит.
   Рисунок свой, сетка 16×16, без картинок. Двигаются только те, кто работает или ждёт. */
(function (root) {
	"use strict";
	var SKIN = [["#f2c9a0", "#d9a777"], ["#e3a977", "#c48a5a"], ["#b97a4e", "#965c36"], ["#8a5636", "#6b3f25"], ["#ffd9ba", "#e6b48f"]];
	var HAIR = ["#2b2025", "#5a3420", "#8c5a2b", "#d9a441", "#b5452c", "#3a3f58", "#cfd2d8"];
	var SHIRT = [["#4f8df7", "#366bc9"], ["#e0704f", "#b9543a"], ["#3fae7a", "#2d875d"], ["#a472e6", "#7f52bd"], ["#e3b23c", "#b98c25"], ["#e2688f", "#b94c70"], ["#3bb1c4", "#2a8696"], ["#c9ccd4", "#9a9eaa"]];
	function hash(text) {
		var h = 2166136261;
		for (var i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 16777619);
		return (h ^ (h >>> 15)) >>> 0;
	}
	function look(id) {
		var h = hash(String(id || "claude"));
		return { skin: SKIN[h % 5], hair: HAIR[(h >>> 4) % 7], shirt: SHIRT[(h >>> 8) % 8], cut: (h >>> 12) % 5, glasses: (h >>> 16) % 4 === 0, beat: (h >>> 20) % 4 };
	}
	function draw(canvas, tick) {
		var g = canvas.getContext("2d"), p = canvas.look, state = canvas.dataset.pose, t = tick + p.beat;
		var r = function (c, x, y, w, h) { g.fillStyle = c; g.fillRect(x, y, w, h || 1); };
		var working = state === "working", waiting = state === "waiting", asleep = state === "idle", typing = working ? t % 2 : 0;
		var y = asleep ? 2 : working && t % 8 === 7 ? 1 : 0;
		g.clearRect(0, 0, 16, 16);
		// тело
		r(p.shirt[0], 4, 11, 8, 5); r(p.shirt[0], 3, 12, 10, 4); r(p.shirt[1], 3, 14, 1, 2); r(p.shirt[1], 12, 14, 1, 2);
		r(p.skin[1], 7, 10, 2, 1);
		// голова
		if (p.cut === 1) r(p.hair, 3, 3 + y, 10, 8);
		r(p.skin[0], 4, 3 + y, 8, 6); r(p.skin[0], 5, 9 + y, 6, 1); r(p.skin[1], 4, 8 + y, 1, 1); r(p.skin[1], 11, 8 + y, 1, 1);
		// волосы: коротко, длинные, пучок, кепка, кудри
		if (p.cut === 3) { r(p.shirt[1], 4, 1 + y, 8, 3); r(p.shirt[0], 5, 0 + y, 6, 1); r(p.shirt[0], 3, 3 + y, 8, 1); }
		else {
			r(p.hair, 5, 0 + y, 6, 1); r(p.hair, 4, 1 + y, 8, 2); r(p.hair, 4, 3 + y, p.cut === 0 ? 5 : 8, 1); r(p.hair, 3, 2 + y, 1, 3); r(p.hair, 12, 2 + y, 1, 3);
			if (p.cut === 2 && y < 2) r(p.hair, 6, 0, 4, 1), r(p.hair, 12, 0, 2, 2);
			if (p.cut === 4) { r(p.hair, 3, 1 + y, 1, 1); r(p.hair, 12, 1 + y, 1, 1); r(p.hair, 5, 4 + y, 1, 1); r(p.hair, 8, 4 + y, 1, 1); r(p.hair, 10, 4 + y, 1, 1); }
		}
		// лицо
		var ink = "#1c1518", blink = !asleep && t % 14 === 3, eye = 6 + y;
		if (asleep || blink) { r(p.skin[1], 5, eye, 2, 1); r(p.skin[1], 9, eye, 2, 1); }
		else { r(ink, 6, eye, 1, 1); r(ink, 9, eye, 1, 1); }
		if (p.glasses && !asleep) { r("#1c1518", 5, eye - 1, 6, 1); r("rgba(190,225,255,.55)", 5, eye, 1, 1); r("rgba(190,225,255,.55)", 10, eye, 1, 1); }
		if (state === "done") { r(ink, 6, 8, 1, 1); r(ink, 7, 9, 2, 1); r(ink, 9, 8, 1, 1); }
		else if (state === "error") { r("#a83232", 7, 8, 2, 1); r("#6fc3ff", 12, 4 + (t % 3), 1, 2); }
		else if (waiting) r(ink, 7, 8, 2, 1);
		if (working) {
			// ноутбук и руки по очереди
			r("#3a3d46", 3, 11, 10, 5); r("#4c505b", 3, 11, 10, 1); r("#d9dde6", 7, 13, 2, 1);
			r(p.skin[0], 2, 14 - typing, 1, 2); r(p.skin[0], 13, 13 + typing, 1, 2);
		} else if (waiting) {
			// машет рукой
			var wave = t % 2;
			r(p.shirt[0], 13, 10, 1, 3); r(p.skin[0], 13 + wave, 7, 1, 3); r(p.skin[0], 13, 9, 1, 1);
		} else if (state === "done") {
			// кружка
			r("#f4f1ea", 9, 12, 4, 3); r("#cfcabf", 9, 14, 4, 1); r("#f4f1ea", 13, 13, 1, 1); r("#6b4a33", 10, 12, 2, 1); r(p.skin[0], 8, 13, 1, 2);
		} else if (asleep) { r("#8d92a0", 13, 3, 2, 1); r("#8d92a0", 14, 1, 1, 1); }
	}
	var tick = 0, timer = 0, still = function () { return false; };
	function step() {
		tick++;
		var alive = 0;
		document.querySelectorAll("canvas.person").forEach(function (c) {
			if (!/^(working|waiting|error)$/.test(c.dataset.pose) || !c.offsetParent || getComputedStyle(c).visibility === "hidden") return;
			alive++;
			draw(c, tick);
		});
		if (!alive || still()) { clearInterval(timer); timer = 0; }
	}
	/** size — желаемая сторона в точках; пиксели рисунка всегда целые, поэтому края ровные. */
	function person(id, state, size) {
		var c = document.createElement("canvas"), dpr = root.devicePixelRatio || 1, side = 16 * Math.max(1, Math.round((size * dpr) / 16)) / dpr;
		c.width = c.height = 16;
		c.className = "person";
		c.dataset.pose = state || "idle";
		c.style.width = c.style.height = side + "px";
		c.look = look(id);
		c.setAttribute("aria-hidden", "true");
		draw(c, tick);
		return c;
	}
	root.MaestroPeople = {
		person: person,
		/** Запустить движение, если есть кому двигаться; само остановится, когда некому. */
		wake: function (isStill) { still = isStill; if (!timer && !still()) timer = setInterval(step, 260); },
	};
})(window);
