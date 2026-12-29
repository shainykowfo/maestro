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
	function ensureAccentOnDark(hex, bgHex) {
		var bg = parseHex(bgHex || "#000000", [0, 0, 0]);
		var c = parseHex(hex, [215, 25, 168]);
		var white = [255, 255, 255];
		var t = 0;
		while (contrastRatio(c, bg) < 4.5 && t < 1) {
			t += 0.08;
			c = mix(parseHex(hex, [215, 25, 168]), white, Math.min(1, t));
		}
		return toHex(c);
	}
	function coverPalette(colors) {
		var src = Array.isArray(colors) && colors.length ? colors : ["#161829", "#3d1e4f", "#1e1b2e"];
		var white = [255, 255, 255];
		var safe = src.slice(0, 3).map(function (hex, i) {
			var rgb = parseHex(hex, i === 0 ? [22, 24, 41] : [61, 30, 79]);
			return darkenForContrast(rgb, white, 6);
		});
		while (safe.length < 3) safe.push(safe[safe.length - 1]);
		var accentRaw = parseHex(src[1] || src[0], [215, 25, 168]);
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
