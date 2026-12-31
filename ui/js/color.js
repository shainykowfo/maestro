/* Maestro — контраст WCAG 2.1 и адаптивные цвета для скина "cover". */
(function (root) {
	"use strict";
	function parseHex(hex, fallback) {
		var h = String(hex || "").trim().replace(/^#/, "");
		if (h.length === 3) h = h[0] + h[0] + h[1] + h[1] + h[2] + h[2];
		if (!/^[0-9a-fA-F]{6}$/.test(h)) return fallback || [18, 18, 22];
		return [parseInt(h.slice(0, 2), 16), parseInt(h.slice(2, 4), 16), parseInt(h.slice(4, 6), 16)];
	}
	function toHex(rgb) {
		function b(v) { return Math.max(0, Math.min(255, Math.round(v))).toString(16).padStart(2, "0"); }
		return "#" + b(rgb[0]) + b(rgb[1]) + b(rgb[2]);
	}
	function srgbToLin(v) {
		var c = v / 255;
		return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
	}
	function luminance(rgb) {
		return 0.2126 * srgbToLin(rgb[0]) + 0.7152 * srgbToLin(rgb[1]) + 0.0722 * srgbToLin(rgb[2]);
	}
	function contrastRatio(a, b) {
		var l1 = luminance(a), l2 = luminance(b);
		return (Math.max(l1, l2) + 0.05) / (Math.min(l1, l2) + 0.05);
	}
	function mix(a, b, t) {
		return [
			Math.round(a[0] + (b[0] - a[0]) * t),
			Math.round(a[1] + (b[1] - a[1]) * t),
			Math.round(a[2] + (b[2] - a[2]) * t),
		];
	}
	function composite(fg, bg, alpha) {
		return mix(bg, fg, alpha);
	}
	function darkenForContrast(rgb, ink, minRatio) {
		var cur = rgb.slice();
		var target = [0, 0, 0];
		var step = 0;
		while (contrastRatio(cur, ink) < minRatio && step < 40) {
			step++;
			cur = mix(rgb, target, step / 40);
		}
		return cur;
	}
	/** Высветляет цвет до читаемого на чёрном, не меняя тона: примесь белого делала бы его серым. */
	function ensureAccentOnDark(hex, bgHex) {
		var bg = parseHex(bgHex || "#000000", [0, 0, 0]), rgb = parseHex(hex, [216, 216, 222]);
		var hi = Math.max.apply(null, rgb), lo = Math.min.apply(null, rgb), top = hi + lo;
		if (hi === lo) { while (contrastRatio(rgb, bg) < 4.5) rgb = mix(rgb, [255, 255, 255], 0.08); return toHex(rgb); }
		var sat = (hi - lo) / (top > 255 ? 510 - top : top), light = top / 510;
		// цвет обложки для фона приглушён, волне нужен живой
		light = Math.max(light, 0.58);
		if (sat > 0.16) sat = Math.max(sat, 0.6);
		var out = rgb;
		for (; light <= 1; light += 0.02) {
			var c = (1 - Math.abs(2 * light - 1)) * sat, m = light - c / 2;
			out = rgb.map(function (v) { return Math.round((m + c * (v - lo) / (hi - lo)) * 255); });
			if (contrastRatio(out, bg) >= 4.5) break;
		}
		return toHex(out);
	}
	function vivid(rgb) {
		var hi = Math.max.apply(null, rgb), lo = Math.min.apply(null, rgb), top = hi + lo;
		return hi === lo ? 0 : (hi - lo) / (top > 255 ? 510 - top : top);
	}
	function isNeutral(rgb) {
		var mx = Math.max(rgb[0], rgb[1], rgb[2]);
		var mn = Math.min(rgb[0], rgb[1], rgb[2]);
		return mx === 0 || (mx - mn) / mx < 0.16;
	}
	function coverPalette(colors) {
		var src = Array.isArray(colors) && colors.length ? colors : ["#2a2a2e", "#202024", "#18181c"];
		var white = [255, 255, 255];
		var safe = src.slice(0, 3).map(function (hex, i) {
			var rgb = parseHex(hex, i === 0 ? [42, 42, 46] : [32, 32, 36]);
			return darkenForContrast(rgb, white, 6);
		});
		while (safe.length < 3) safe.push(safe[safe.length - 1]);
		// волна — первый заметный цвет картинки, а не её тёмный фон
		var tones = src.slice(0, 3).map(function (hex) { return parseHex(hex, [42, 42, 46]); });
		var primaryRaw = tones.filter(function (c) { return vivid(c) >= 0.35; })[0] || tones[0];
		var accentRaw = isNeutral(primaryRaw) ? [216, 216, 222] : primaryRaw;
		return {
			c1: toHex(safe[0]),
			c2: toHex(safe[1]),
			c3: toHex(safe[2]),
			accent: ensureAccentOnDark(toHex(accentRaw), "#000000"),
			accentRaw: toHex(accentRaw),
			muted: "rgba(255, 255, 255, 0.78)",
		};
	}
	function rgba(rgb, a) {
		return "rgba(" + rgb[0] + "," + rgb[1] + "," + rgb[2] + "," + Math.max(0, Math.min(1, a)).toFixed(3) + ")";
	}
	var api = {
		parseHex: parseHex,
		toHex: toHex,
		luminance: luminance,
		contrastRatio: contrastRatio,
		mix: mix,
		composite: composite,
		ensureAccentOnDark: ensureAccentOnDark,
		coverPalette: coverPalette,
		rgba: rgba,
	};
	if (typeof module !== "undefined" && module.exports) module.exports = api;
	root.MaestroColor = api;
})(typeof window !== "undefined" ? window : globalThis);
