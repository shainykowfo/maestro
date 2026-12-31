/* Maestro — студия: пиксельная комната, где у каждого чата Claude свой стол.
   Рисунок свой, целиком в коде. Комната рисуется один раз, поверх неё — люди, свет экранов и подсказки.
   Кто работает — печатает, кому нужен ответ — встаёт с поднятой рукой, кто закончил — уходит на диван с кофе. */
(function (root) {
	"use strict";
	const SKIN = [["#f6cfa8", "#dda67c", "#eb9a86"], ["#e8b083", "#c78a5e", "#d98468"], ["#c08254", "#99603a", "#b56a4c"], ["#8f5a3a", "#6d4029", "#8d4f38"], ["#ffdfc4", "#e8b795", "#f0a596"]];
	const HAIR = [["#3b2a2c", "#57403f", "#261a1e"], ["#6d4027", "#92593a", "#4a2a1a"], ["#a5703a", "#cd9654", "#7a4f27"], ["#e0b04c", "#f6d37d", "#b38430"], ["#b9502f", "#de7549", "#87351f"], ["#434a68", "#626b90", "#2d3249"], ["#c9ccd6", "#eceef4", "#9a9eac"], ["#20202a", "#3a3a4a", "#121218"]];
	const WEAR = [["#4d7fd6", "#6f9ded", "#335da6"], ["#d9694a", "#f08b6c", "#aa4a31"], ["#3f9d74", "#61bd93", "#2b7354"], ["#8b67cc", "#aa8ae4", "#664a9c"], ["#dba53a", "#f3c568", "#aa7c25"], ["#c95f80", "#e5839f", "#97425d"], ["#38909f", "#59b1bf", "#266a76"], ["#d5d3cc", "#f2f0ea", "#a5a39c"], ["#3d4254", "#565d75", "#292d3b"]];
	const HEADS = [
		["....jHHHHj....", "..jHHhhhHHHj..", ".jHHhhhhHHHHj.", ".HHhhHHHHHHHH.", "jHHHHHHHHHHHHj", "jHHsSSSHHHSsHj", "jHsSSSSSSSSsHj", ".HSSSSSSSSSSH.", ".sSSSSSSSSSSs.", ".sSSSSSSSSSSs.", ".sSBSSSSSSBSs.", "..sSSSssSSSs..", "...ssSSSSss...", ".....ssss....."],
		["....HHHHHH....", "..HHhhhhHHHj..", ".HHhhHHHHHHHj.", "jHhhHHjHHHHHHj", "jHHHHjSjHHHHHj", "jHHHjSSSjHHHHj", "jHHjSSSSSjHHHj", "jHHSSSSSSSSHHj", "jHsSSSSSSSSsHj", "jHsSSSSSSSSsHj", "jHsBSSSSSSBsHj", "jHHsSSssSSsHHj", "jHHjssSSssjHHj", ".jHj.ssss.jHj."],
		[".....jHHHj....", "....jHhhHHj...", ".....jHHHj....", "..jHHHHHHHHj..", ".jHhhhHHHHHHj.", ".HhhHHHHHHHHH.", "jHHHsSSSSsHHHj", "jHsSSSSSSSSsHj", ".sSSSSSSSSSSs.", ".sSSSSSSSSSSs.", ".sSBSSSSSSBSs.", "..sSSSssSSSs..", "...ssSSSSss...", ".....ssss....."],
		["....cCCCCc....", "..cCLLLCCCCc..", ".cCLLCCCCCCCc.", ".CCCCCCCCCCCC.", "cCCCCCCCCCCCCc", "ccccccccccccccc", "jHsSSSSSSSSsHj", ".HSSSSSSSSSSH.", ".sSSSSSSSSSSs.", ".sSSSSSSSSSSs.", ".sSBSSSSSSBSs.", "..sSSSssSSSs..", "...ssSSSSss...", ".....ssss....."],
		["...jHj.jHj....", ".jHhHHHHhHHj..", "jHhhHhHHHHhHj.", "HHhHHHHhHHHHHj", "jHHHhHHHHHhHHH", "HHhHsSHHsSHHHj", "jHHsSSSSSSsHHH", "HHSSSSSSSSSSHj", "jsSSSSSSSSSSsj", ".sSSSSSSSSSSs.", ".sSBSSSSSSBSs.", "..sSSSssSSSs..", "...ssSSSSss...", ".....ssss....."],
		["....jHHHHj....", "..jHhhhhHHHj..", ".jHhhHHHHHHHj.", ".HHHHHHHHHHHH.", ".HHjjHHHHjjHH.", ".HsSSSSSSSSsH.", ".sSSSSSSSSSSs.", ".sSSSSSSSSSSs.", ".sSSSSSSSSSSs.", ".sSSSSSSSSSSs.", ".jSSSSSSSSSSj.", "..jHHjssjHHj..", "...jHHHHHHj...", ".....jjjj....."],
	];
	function hash(text) {
		let h = 2166136261;
		for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 16777619);
		return (h ^ (h >>> 15)) >>> 0;
	}
	const rnd = (n) => { const v = Math.sin(n * 127.1 + 311.7) * 43758.5453; return v - Math.floor(v); };
	const canvasOf = (w, h) => Object.assign(document.createElement("canvas"), { width: Math.max(1, w), height: Math.max(1, h) });

	/* ---------- человек ---------- */
	/* Десять разных обликов: свой набор причёски, одежды, кожи и мелочей. Чат всегда получает один и тот же. */
	const LOOKS = [
		{ skin: ["#f6cfa8", "#dda67c", "#eb9a86"], hair: ["#3b2a2c", "#57403f", "#261a1e"], wear: ["#4d7fd6", "#6f9ded", "#335da6"], outfit: "hoodie", hairStyle: "short", extra: "glasses", eye: "#3b2a2c", pants: "#39405a", shoe: "#1d1a20" },
		{ skin: ["#ffdfc4", "#e8b795", "#f0a596"], hair: ["#6d4027", "#92593a", "#4a2a1a"], wear: ["#d9694a", "#f08b6c", "#aa4a31"], outfit: "sweater", hairStyle: "curly", extra: "freckles", eye: "#4b3524", pants: "#4b4038", shoe: "#2c2019" },
		{ skin: ["#8f5a3a", "#6d4029", "#8d4f38"], hair: ["#20202a", "#3a3a4a", "#121218"], wear: ["#3f9d74", "#61bd93", "#2b7354"], outfit: "shirt", hairStyle: "long", extra: "earring", eye: "#241a1a", pants: "#2f3340", shoe: "#161218" },
		{ skin: ["#f6cfa8", "#dda67c", "#eb9a86"], hair: ["#b9502f", "#de7549", "#87351f"], wear: ["#8b67cc", "#aa8ae4", "#664a9c"], outfit: "turtleneck", hairStyle: "bun", extra: "glasses", eye: "#3d5f3b", pants: "#3b3550", shoe: "#231f2e" },
		{ skin: ["#e8b083", "#c78a5e", "#d98468"], hair: ["#e0b04c", "#f6d37d", "#b38430"], wear: ["#dba53a", "#f3c568", "#aa7c25"], outfit: "jacket", hairStyle: "part", extra: "none", eye: "#4a5a78", pants: "#3c4358", shoe: "#26232a" },
		{ skin: ["#c08254", "#99603a", "#b56a4c"], hair: ["#26232c", "#403b48", "#141118"], wear: ["#c95f80", "#e5839f", "#97425d"], outfit: "cardigan", hairStyle: "buzz", extra: "beard", eye: "#2e211c", pants: "#4a3f3a", shoe: "#241c18" },
		{ skin: ["#ffdfc4", "#e8b795", "#f0a596"], hair: ["#a5703a", "#cd9654", "#7a4f27"], wear: ["#38909f", "#59b1bf", "#266a76"], outfit: "overalls", hairStyle: "wavy", extra: "freckles", eye: "#3f6b6f", pants: "#2e4a5c", shoe: "#1b232c" },
		{ skin: ["#e8b083", "#c78a5e", "#d98468"], hair: ["#c9ccd6", "#eceef4", "#9a9eac"], wear: ["#3d4254", "#565d75", "#292d3b"], outfit: "vest", hairStyle: "ponytail", extra: "glasses", eye: "#3d4b6b", pants: "#3a3a48", shoe: "#1c1a22" },
		{ skin: ["#8f5a3a", "#6d4029", "#8d4f38"], hair: ["#20202a", "#3a3a4a", "#121218"], wear: ["#d5d3cc", "#f2f0ea", "#a5a39c"], outfit: "stripe", hairStyle: "afro", extra: "none", eye: "#2c2020", pants: "#39405a", shoe: "#221d1d" },
		{ skin: ["#f6cfa8", "#dda67c", "#eb9a86"], hair: ["#434a68", "#626b90", "#2d3249"], wear: ["#d9694a", "#f08b6c", "#aa4a31"], outfit: "polo", hairStyle: "bob", extra: "none", eye: "#39405a", pants: "#3b3f52", shoe: "#1b1a22" },
	];
	const looks = new Map(), given = new Map();
	/** Облики раздаёт программа: у открытых чатов они разные и одинаковы во всех окнах. */
	function setLooks(list) {
		for (const a of list) if (a.look != null && given.get(a.id) !== a.look) { given.set(a.id, a.look); looks.delete(a.id); }
	}
	function look(id) {
		id = String(id || "claude");
		if (!looks.has(id)) {
			const h = hash(id), base = LOOKS[(given.has(id) ? given.get(id) : h) % LOOKS.length];
			looks.set(id, Object.assign({ glasses: base.extra === "glasses", beat: (h >>> 21) % 24 }, base));
		}
		return looks.get(id);
	}
	/* Плотность рисунка в 1,5 раза выше прежней: старые вещи рисуются через px и остаются чёткими, люди и кот — новым рисунком в пикселях холста. */
	const S = 1.5;
	const raw = (g, c, x, y, w = 1, h = 1) => { g.fillStyle = c; g.fillRect(x, y, w, h); };
	const px = (g, c, x, y, w = 1, h = 1) => raw(g, c, Math.round(x * S), Math.round(y * S), Math.max(1, Math.round(w * S)), Math.max(1, Math.round(h * S)));
	const P = (v) => Math.round(v * S);
	function drawMap(g, map, x, y, p) {
		const pal = { H: p.hair[0], h: p.hair[1], j: p.hair[2], S: p.skin[0], s: p.skin[1], B: p.skin[2], C: p.wear[0], L: p.wear[1], c: p.wear[2] };
		for (let r = 0; r < map.length; r++) for (let c = 0; c < map[r].length; c++) { const k = map[r][c]; if (k !== ".") px(g, pal[k], x + c, y + r); }
	}
	function drawHead(g, p, x, y, o) {
		drawMap(g, p.head, x, y, p);
		const eye = "#231a20", look2 = o.look || 0;
		if (o.shut) { px(g, p.skin[1], x + 3, y + 9, 2); px(g, p.skin[1], x + 9, y + 9, 2); }
		else { px(g, eye, x + 4 + look2, y + 8, 1, 2); px(g, eye, x + 9 + look2, y + 8, 1, 2); }
		if (p.glasses) { const c = "#2a2630"; px(g, c, x + 2, y + 7, 4); px(g, c, x + 8, y + 7, 4); px(g, c, x + 6, y + 8, 2); px(g, "rgba(200,230,255,.45)", x + 3, y + 8); px(g, "rgba(200,230,255,.45)", x + 8, y + 8); }
		if (o.mouth) px(g, "#9c4a44", x + 6, y + 11, 2);
		if (o.phones) { px(g, "#1b1c24", x + 2, y, 10); px(g, "#1b1c24", x + 1, y + 1, 2); px(g, "#1b1c24", x + 11, y + 1, 2); px(g, "#1b1c24", x, y + 2, 1, 5); px(g, "#1b1c24", x + 13, y + 2, 1, 5); px(g, "#f2b33d", x - 1, y + 6, 2, 4); px(g, "#f2b33d", x + 13, y + 6, 2, 4); }
	}
	/** Плечи и руки: x — левый край головы, y — верх плеч. */
	function drawTorso(g, p, x, y, h, armL, armR) {
		const [c, l, d] = p.wear;
		px(g, p.skin[1], x + 5, y - 1, 4, 2);
		px(g, c, x + 1, y, 12, h); px(g, c, x, y + 1, 14, h - 1); px(g, l, x + 2, y, 3); px(g, l, x + 1, y + 1, 2, 2); px(g, d, x + 5, y, 4); px(g, d, x + 6, y + 1, 2);
		px(g, d, x + 2, y + 4, 1, h - 4); px(g, d, x + 11, y + 4, 1, h - 4);
		px(g, c, x - 1, y + 2 + armL, 3, h - 2 - armL); px(g, l, x - 1, y + 2 + armL, 1, 3); px(g, d, x + 12, y + 2 + armR, 3, h - 2 - armR); px(g, c, x + 12, y + 2 + armR, 2, h - 2 - armR);
	}
	function standing(g, p, x, y, o) {
		const step = o.step || 0;
		px(g, "rgba(0,0,0,.28)", x, y - 1, 14, 2);
		px(g, p.pants, x + 3, y - 9, 3, 8 - (step === 1 ? 1 : 0)); px(g, p.pants, x + 8, y - 9, 3, 8 - (step === 2 ? 1 : 0));
		px(g, "#1d1a20", x + 2, y - 2 - (step === 1 ? 1 : 0), 4, 2); px(g, "#1d1a20", x + 8, y - 2 - (step === 2 ? 1 : 0), 4, 2);
		drawTorso(g, p, x, y - 20, 11, step === 1 ? 1 : 0, step === 2 ? 1 : 0);
		drawHead(g, p, x, y - 33 + (step ? 1 : 0), o);
	}

	/* ---------- человек: новый рисунок, шаг 21×21 пиксель на голову и 21 на плечи ---------- */
	function hairRow(g, L, hx, hy, r, a, b) {
		for (let c = a; c <= b; c++) { const k = ((c * 7 + r * 11) % 13 + 13) % 13; raw(g, k === 0 ? L.hair[1] : k === 5 ? L.hair[2] : L.hair[0], hx + c, hy + r); }
	}
	function drawHair(g, L, hx, hy, layer) {
		const r = (row, a, b) => hairRow(g, L, hx, hy, row, a, b), st = L.hairStyle;
		if (layer === "back") {
			if (st === "bob" || st === "long" || st === "wavy") {
				r(1, 4, 16); r(2, 3, 17); r(3, 2, 18);
				const bottom = st === "bob" ? 14 : st === "long" ? 20 : 16;
				for (let y = 4; y <= bottom; y++) {
					const w = st === "wavy" ? (y % 4 === 1 ? 2 : 3) : st === "long" ? 3 : 2;
					r(y, 2, 2 + w - 1); r(y, 18 - w + 1, 18);
				}
			} else if (st === "bun") { r(-3, 9, 11); r(-2, 8, 12); r(-1, 8, 12); r(0, 9, 11); }
			else if (st === "ponytail") { r(1, 16, 18); r(2, 17, 20); r(3, 18, 20); r(4, 18, 20); r(5, 18, 20); r(6, 17, 20); r(7, 17, 19); r(8, 17, 18); }
			else if (st === "curly") { r(0, 7, 13); r(1, 4, 16); r(2, 3, 17); r(3, 2, 18); r(4, 2, 18); r(5, 2, 4); r(5, 16, 18); r(6, 2, 3); r(6, 17, 18); }
			else if (st === "afro") {
				for (let y = -2; y <= 11; y++) for (let c = -1; c <= 21; c++) { const d = (c - 10) * (c - 10) / 1.1 + (y - 4) * (y - 4); if (d <= 88) { const k = ((c * 7 + y * 11) % 13 + 13) % 13; raw(g, k === 0 ? L.hair[1] : k === 5 ? L.hair[2] : L.hair[0], hx + c, hy + y); } }
			}
			return;
		}
		if (st === "short" || st === "ponytail") { r(0, 7, 13); r(1, 5, 15); r(2, 4, 16); r(3, 3, 17); r(4, 3, 17); r(5, 3, 5); r(5, 8, 12); r(5, 15, 17); r(6, 3, 4); r(6, 16, 17); r(7, 3, 4); r(7, 16, 17); }
		else if (st === "buzz") { r(0, 8, 12); r(1, 6, 14); r(2, 5, 15); r(3, 4, 16); r(4, 4, 5); r(4, 15, 16); }
		else if (st === "part") { r(0, 6, 14); r(1, 5, 16); r(2, 4, 17); r(3, 3, 17); r(4, 3, 17); r(5, 3, 8); r(5, 12, 17); r(6, 3, 5); r(6, 15, 17); r(7, 3, 4); r(7, 16, 17); }
		else if (st === "bun") { r(0, 6, 14); r(1, 5, 15); r(2, 4, 16); r(3, 3, 17); r(4, 3, 17); r(5, 3, 5); r(5, 15, 17); r(6, 3, 4); r(6, 16, 17); }
		else if (st === "curly") { r(0, 6, 14); r(1, 4, 16); r(2, 3, 17); r(3, 3, 17); r(4, 3, 17); r(5, 3, 5); r(5, 15, 17); r(6, 3, 4); r(6, 16, 17); }
		else if (st === "afro") { r(0, 6, 14); r(1, 4, 16); r(2, 3, 17); r(3, 3, 17); r(4, 4, 16); }
		else { r(0, 6, 14); r(1, 5, 15); r(2, 4, 16); r(3, 3, 17); r(4, 3, 17); r(5, 3, 6); r(5, 14, 17); r(6, 3, 4); r(6, 16, 17); }
	}
	function drawHead2(g, L, hx, hy, o) {
		o = o || {};
		const sk = L.skin, brow = L.hair[2] || L.hair[0], ec = L.eye || "#342a2e", look = o.look || 0, lookY = o.down ? 1 : 0;
		drawHair(g, L, hx, hy, "back");
		const half = [3, 4, 5, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 5, 5, 4, 4, 3];
		for (let rr = 0; rr < half.length; rr++) {
			const y = rr + 2, hw = half[rr];
			for (let c = 10 - hw; c <= 10 + hw; c++) {
				let col = sk[0];
				if (c === 10 - hw || (c === 10 + hw && rr > 2)) col = sk[1];
				if (rr >= 15 || (rr >= 13 && (c === 10 - hw || c === 10 + hw))) col = sk[1];
				if (rr === 0 && c > 5 && c < 15) col = sk[0];
				raw(g, col, hx + c, hy + y);
			}
		}
		raw(g, sk[1], hx + 2, hy + 10, 2, 3); raw(g, sk[1], hx + 18, hy + 10, 2, 3); raw(g, sk[2], hx + 2, hy + 11, 1, 1); raw(g, sk[2], hx + 18, hy + 11, 1, 1);
		raw(g, sk[2], hx + 5, hy + 13, 2, 1); raw(g, sk[2], hx + 14, hy + 13, 2, 1);
		raw(g, sk[1], hx + 10, hy + 14, 2, 1); raw(g, sk[2], hx + 10, hy + 15, 2, 1);
		if (o.eyes === "x") {
			const d = "#5a1b18";
			for (const c of [6, 8, 12, 14]) raw(g, d, hx + c, hy + 10, 1, 1);
			raw(g, d, hx + 7, hy + 11, 1, 1); raw(g, d, hx + 13, hy + 11, 1, 1);
			raw(g, d, hx + 6, hy + 12, 1, 1); raw(g, d, hx + 8, hy + 12, 1, 1); raw(g, d, hx + 12, hy + 12, 1, 1); raw(g, d, hx + 14, hy + 12, 1, 1);
		} else if (o.shut) {
			raw(g, sk[2], hx + 6, hy + 11, 3, 1); raw(g, sk[2], hx + 12, hy + 11, 3, 1); raw(g, "#4a3530", hx + 6, hy + 12, 3, 1); raw(g, "#4a3530", hx + 12, hy + 12, 3, 1);
		} else {
			raw(g, "#fbf7ef", hx + 6, hy + 10, 3, 2); raw(g, "#fbf7ef", hx + 12, hy + 10, 3, 2);
			raw(g, ec, hx + 7 + look, hy + 10 + lookY, 2, 2); raw(g, ec, hx + 13 + look, hy + 10 + lookY, 2, 2);
			raw(g, "#1c141a", hx + 7 + look, hy + 11 + lookY, 1, 1); raw(g, "#1c141a", hx + 13 + look, hy + 11 + lookY, 1, 1);
			raw(g, "#ffffff", hx + 7 + look, hy + 10 + lookY, 1, 1); raw(g, "#ffffff", hx + 13 + look, hy + 10 + lookY, 1, 1);
		}
		if (o.mood === "up") { raw(g, brow, hx + 5, hy + 7, 4, 1); raw(g, brow, hx + 12, hy + 7, 4, 1); raw(g, brow, hx + 5, hy + 8, 1, 1); raw(g, brow, hx + 15, hy + 8, 1, 1); }
		else if (o.mood === "sad") { raw(g, brow, hx + 7, hy + 8, 2, 1); raw(g, brow, hx + 5, hy + 9, 2, 1); raw(g, brow, hx + 12, hy + 8, 2, 1); raw(g, brow, hx + 14, hy + 9, 2, 1); }
		else { raw(g, brow, hx + 5, hy + 8, 4, 1); raw(g, brow, hx + 12, hy + 8, 4, 1); }
		const mc = "#9c4a44", mouth = o.mouth || "smile";
		if (mouth === "open") { raw(g, "#6b3030", hx + 9, hy + 16, 3, 3); raw(g, "#d97b74", hx + 10, hy + 18, 1, 1); raw(g, mc, hx + 9, hy + 16, 3, 1); }
		else if (mouth === "frown") { raw(g, mc, hx + 9, hy + 17, 3, 1); raw(g, mc, hx + 8, hy + 16, 1, 1); raw(g, mc, hx + 12, hy + 16, 1, 1); }
		else if (mouth === "flat") { raw(g, mc, hx + 9, hy + 17, 3, 1); }
		else { raw(g, mc, hx + 9, hy + 16, 1, 1); raw(g, mc, hx + 10, hy + 17, 2, 1); raw(g, mc, hx + 12, hy + 16, 1, 1); }
		if (L.extra === "freckles") { for (const c of [5, 7, 13, 15]) raw(g, "#b9785a", hx + c, hy + 13, 1, 1); raw(g, "#b9785a", hx + 6, hy + 14, 1, 1); raw(g, "#b9785a", hx + 14, hy + 14, 1, 1); }
		if (L.extra === "beard") {
			for (const [rr, a, b] of [[14, 5, 15], [15, 6, 14], [16, 7, 13], [17, 8, 8], [17, 12, 12], [18, 9, 11]]) for (let c = a; c <= b; c++) if ((c + rr) % 2 === 0 || rr < 16) raw(g, L.hair[2], hx + c, hy + rr);
			raw(g, L.hair[2], hx + 8, hy + 15, 5, 1);
		}
		if (L.extra === "earring") { raw(g, "#f2c55d", hx + 1, hy + 13, 1, 1); raw(g, "#f2c55d", hx + 19, hy + 13, 1, 1); }
		if (L.extra === "glasses") {
			const fc = "#2b2b38";
			for (const [a, b] of [[4, 9], [11, 16]]) { raw(g, fc, hx + a, hy + 9, b - a + 1, 1); raw(g, fc, hx + a, hy + 12, b - a + 1, 1); raw(g, fc, hx + a, hy + 9, 1, 4); raw(g, fc, hx + b, hy + 9, 1, 4); raw(g, "rgba(210,235,255,.40)", hx + a + 1, hy + 10, 1, 1); }
			raw(g, fc, hx + 10, hy + 10, 1, 1);
		}
		drawHair(g, L, hx, hy, "front");
		if (o.phones) { raw(g, "#1b1c24", hx + 4, hy - 2, 13, 2); raw(g, "#1b1c24", hx + 1, hy + 5, 2, 8); raw(g, "#1b1c24", hx + 18, hy + 5, 2, 8); raw(g, "#f2b33d", hx + 1, hy + 10, 2, 2); raw(g, "#f2b33d", hx + 18, hy + 10, 2, 2); }
	}
	function limb(g, col, x1, y1, x2, y2, w) {
		const n = Math.max(1, Math.max(Math.abs(x2 - x1), Math.abs(y2 - y1)));
		for (let i = 0; i <= n; i++) { const t = i / n; raw(g, col, Math.round(x1 + (x2 - x1) * t - w / 2), Math.round(y1 + (y2 - y1) * t - w / 2), w, w); }
	}
	function drawTop(g, L, cx, ty, hh) {
		const [w0, w1, w2] = L.wear, sk = L.skin[0], skd = L.skin[1], x0 = cx - 10, H = hh || 34;
		raw(g, sk, cx - 3, ty - 2, 7, 5); raw(g, skd, cx + 2, ty - 3, 2, 4);
		for (let r = 0; r < H; r++) {
			const y = ty + r, a = r === 0 ? cx - 7 : r === 1 ? cx - 9 : x0, b = r === 0 ? cx + 7 : r === 1 ? cx + 9 : cx + 10;
			raw(g, w0, a, y, b - a + 1, 1);
			raw(g, w1, a, y, 2, 1); raw(g, w2, b - 1, y, 2, 1);
			if (r % 9 === 4) raw(g, w2, cx + 5, y, 3, 1);
			if (r % 11 === 7) raw(g, w2, cx - 7, y, 2, 1);
		}
		const o = L.outfit, inner = "#f2ede4", innerD = "#c9c0b0";
		if (o === "hoodie") { raw(g, w2, cx - 7, ty, 15, 2); raw(g, w1, cx - 5, ty + 1, 11, 1); raw(g, inner, cx - 4, ty + 4, 1, Math.min(12, H - 4)); raw(g, inner, cx + 4, ty + 4, 1, Math.min(12, H - 4)); raw(g, w2, cx - 7, ty + 20, 15, 1); raw(g, w2, cx - 6, ty + 21, 13, 1); }
		else if (o === "sweater") { raw(g, w1, cx - 5, ty + 1, 11, 2); raw(g, w2, cx - 5, ty + 3, 11, 1); for (let r = 6; r < H; r += 4) for (let c = -8; c <= 8; c += 4) raw(g, w1, cx + c + ((r >> 2) & 1) * 2, ty + r, 2, 1); }
		else if (o === "shirt") { raw(g, inner, cx - 3, ty + 1, 3, 3); raw(g, inner, cx + 1, ty + 1, 3, 3); raw(g, innerD, cx - 1, ty + 2, 3, 2); for (let r = 6; r < H; r += 6) raw(g, w2, cx, ty + r, 2, 2); raw(g, w2, cx, ty + 3, 1, H - 3); }
		else if (o === "turtleneck") { raw(g, w0, cx - 4, ty - 4, 9, 5); raw(g, w2, cx - 4, ty + 1, 9, 1); raw(g, w2, cx - 4, ty - 1, 9, 1); raw(g, w1, cx - 3, ty - 3, 5, 1); }
		else if (o === "jacket") { raw(g, inner, cx - 5, ty + 2, 11, H - 2); raw(g, innerD, cx - 1, ty + 4, 3, Math.min(18, H - 4)); raw(g, w2, cx - 6, ty + 2, 2, H - 2); raw(g, w2, cx + 5, ty + 2, 2, H - 2); raw(g, w1, cx - 8, ty + 3, 2, 8); raw(g, w1, cx + 7, ty + 3, 2, 8); raw(g, "#d8b45a", cx, ty + 4, 1, 2); }
		else if (o === "cardigan") { raw(g, inner, cx - 4, ty + 2, 9, H - 2); raw(g, w2, cx - 5, ty + 2, 2, H - 2); raw(g, w2, cx + 4, ty + 2, 2, H - 2); for (let r = 5; r < Math.min(H, 26); r += 5) raw(g, w2, cx, ty + r, 2, 2); raw(g, w1, cx - 6, ty + 1, 4, 2); raw(g, w1, cx + 3, ty + 1, 4, 2); }
		else if (o === "overalls") { raw(g, inner, cx - 7, ty + 1, 5, 9); raw(g, inner, cx + 3, ty + 1, 5, 9); raw(g, w2, cx - 7, ty, 4, Math.min(14, H)); raw(g, w2, cx + 4, ty, 4, Math.min(14, H)); raw(g, "#e8c15a", cx - 6, ty + 8, 2, 2); raw(g, "#e8c15a", cx + 5, ty + 8, 2, 2); raw(g, w1, cx - 5, ty + 13, 11, 2); }
		else if (o === "vest") { raw(g, inner, cx - 8, ty + 1, 4, 10); raw(g, inner, cx + 5, ty + 1, 4, 10); raw(g, innerD, cx - 8, ty + 11, 4, 1); raw(g, innerD, cx + 5, ty + 11, 4, 1); raw(g, w2, cx - 5, ty + 2, 11, H - 2); raw(g, w0, cx - 4, ty + 2, 9, H - 2); raw(g, w1, cx - 1, ty + 3, 2, H - 6); for (let r = 6; r < H; r += 6) raw(g, w2, cx, ty + r, 2, 2); }
		else if (o === "stripe") { for (let r = 2; r < H; r += 4) raw(g, w1, cx - 9, ty + r, 19, 2); raw(g, inner, cx - 3, ty + 1, 2, 2); raw(g, inner, cx + 2, ty + 1, 2, 2); }
		else if (o === "polo") { raw(g, w2, cx - 4, ty + 1, 3, 4); raw(g, w2, cx + 2, ty + 1, 3, 4); raw(g, innerD, cx - 1, ty + 1, 3, 3); raw(g, w2, cx, ty + 5, 2, 2); raw(g, w2, cx, ty + 9, 2, 2); }
	}

	function hand(g, L, x, y, w = 6, h = 5) {
		raw(g, L.skin[1], x, y, w, h); raw(g, L.skin[0], x + 1, y, w - 2, h - 1);
		for (let i = 2; i < w - 1; i += 2) raw(g, L.skin[2], x + i, y + 1, 1, h - 2);
	}
	function mug(g, x, y, w, h) {
		raw(g, "#f2ede4", x, y, w, h); raw(g, "#fffaf0", x, y, w, 1); raw(g, "#cbc4b7", x + w - 2, y + 1, 2, h - 1); raw(g, "#b3aa99", x, y + h - 1, w, 1); raw(g, "#6b4630", x + 1, y, w - 2, 2);
		raw(g, "#f2ede4", x + w, y + 2, 3, 1); raw(g, "#cbc4b7", x + w + 2, y + 3, 1, h - 4); raw(g, "#f2ede4", x + w, y + h - 2, 3, 1);
	}
	/** Тело за столом до столешницы; руки на столе рисуются после стола и ноутбука. */
	function drawSeat(g, L, cx, HP, deskY, pose, t, music, pass) {
		const n = t + L.beat;
		if (pass === "hands") {
			if (pose === "working") { const l = n % 4 < 2 ? 0 : 1, r = 1 - l; raw(g, L.wear[2], cx - 21, deskY - 7 - l, 6, 2); raw(g, L.wear[2], cx + 15, deskY - 7 - r, 6, 2); hand(g, L, cx - 21, deskY - 6 - l, 6, 5); hand(g, L, cx + 15, deskY - 6 - r, 6, 5); }
			else if (pose === "waiting") hand(g, L, cx - 21, deskY - 6, 6, 5);
			return;
		}
		const ty = HP + 20;
		if (pose === "waiting") {
			const HY = HP - 11, ty2 = HY + 20, wv = (n >> 2) % 2, hy = HY + (n % 44 === 0 ? 1 : 0);
			drawTop(g, L, cx, ty2);
			raw(g, L.wear[0], cx - 16, ty2 + 3, 6, deskY - ty2 - 3 + 4); raw(g, L.wear[1], cx - 16, ty2 + 3, 1, deskY - ty2 + 1); raw(g, L.wear[2], cx - 11, ty2 + 3, 1, deskY - ty2 + 1);
			limb(g, L.wear[0], cx + 12, ty2 + 4, cx + 14 + wv, HY - 5, 5);
			const hx = cx + 10 + wv, hyh = HY - 15;
			raw(g, L.skin[1], hx, hyh, 9, 10); raw(g, L.skin[0], hx + 1, hyh + 1, 7, 8);
			for (const c of [3, 5]) raw(g, L.skin[2], hx + c, hyh + 2, 1, 6);
			raw(g, L.skin[1], hx - 2, hyh + 4, 3, 3);
			drawHead2(g, L, cx - 10, hy, { mouth: "open", mood: "up", look: 0, phones: music });
			return;
		}
		if (pose === "error") {
			const EY = HP + 4;
			drawTop(g, L, cx, HP + 22);
			limb(g, L.wear[0], cx - 12, HP + 26, cx - 14, EY + 13, 5); limb(g, L.wear[0], cx + 12, HP + 26, cx + 14, EY + 13, 5);
			drawHead2(g, L, cx - 10, EY, { eyes: "x", mood: "sad", mouth: "frown", phones: music });
			hand(g, L, cx - 18, EY + 6, 6, 6); hand(g, L, cx + 12, EY + 6, 6, 6);
			return;
		}
		drawTop(g, L, cx, ty);
		if (pose === "idle") { drawHead2(g, L, cx - 8, HP + 7, { shut: true, mouth: "flat", phones: music }); return; }
		const bob = pose === "working" && n % 26 < 2 ? 1 : 0, nod = music && n % 6 < 3 ? 1 : 0;
		raw(g, L.wear[0], cx - 16, ty + 4, 6, deskY - ty - 4 + 4); raw(g, L.wear[1], cx - 16, ty + 4, 1, deskY - ty); raw(g, L.wear[2], cx - 11, ty + 4, 1, deskY - ty);
		raw(g, L.wear[0], cx + 11, ty + 4, 6, deskY - ty - 4 + 4); raw(g, L.wear[1], cx + 11, ty + 4, 1, deskY - ty); raw(g, L.wear[2], cx + 16, ty + 4, 1, deskY - ty);
		drawHead2(g, L, cx - 10, HP + bob + nod, { shut: n % 43 < 2, down: pose === "working", look: pose === "working" ? (n % 80 > 60 ? 1 : 0) : 0, mouth: pose === "working" ? "flat" : "smile", phones: music });
	}
	/** Человек стоит или идёт: 51 пиксель в высоту. */
	function drawStand(g, L, cx, F, o) {
		o = o || {}; const step = o.step || 0, n = o.n || 0, H = F - 51, ty = F - 31;
		const lp = step === 1 ? 2 : 0, rp = step === 2 ? 2 : 0;
		raw(g, L.pants, cx - 8, F - 12, 7, 9 - (lp ? 1 : 0)); raw(g, L.pants, cx + 1, F - 12, 7, 9 - (rp ? 1 : 0));
		raw(g, "rgba(0,0,0,.22)", cx - 7, F - 12, 1, 8 - (lp ? 1 : 0)); raw(g, L.pants, cx + 5, F - 11, 2, 8 - (rp ? 1 : 0)); raw(g, L.pants, cx - 1, F - 9, 3, 4);
		const sc = L.shoe || "#1d1a20";
		raw(g, sc, cx - 10, F - 4 - lp, 9, 4); raw(g, sc, cx + 1, F - 4 - rp, 9, 4); raw(g, "#454456", cx - 9, F - 4 - lp, 6, 1); raw(g, "#454456", cx + 2, F - 4 - rp, 6, 1);
		drawTop(g, L, cx, ty, 19);
		const sw = step === 1 ? 2 : step === 2 ? -2 : 0;
		limb(g, L.wear[0], cx - 11, ty + 5, cx - 12 - sw, F - 16, 5); limb(g, L.wear[0], cx + 11, ty + 5, cx + 12 + sw, F - 16, 5);
		if (o.mug) {
			const sip = o.sip, my = sip ? H + 13 : F - 19;
			hand(g, L, cx - 15, F - 18, 5, 5);
			limb(g, L.wear[0], cx + 11, ty + 5, cx + 10, my + 4, 5);
			mug(g, cx + 5, my, 8, 8); hand(g, L, cx + 4, my + 4, 5, 5); hand(g, L, cx + 13, my + 3, 5, 4);
			if (!sip) for (let i = 0; i < 3; i++) raw(g, `rgba(255,255,255,${.35 - i * .1})`, cx + 8 + ((n >> 2) + i) % 3, my - 3 - i * 2, 1, 1);
		} else {
			const off = o.phone; hand(g, L, cx - 15, F - 18 - (sw > 0 ? 1 : 0), 5, 5); hand(g, L, cx + 10, F - 18 - (sw < 0 ? 1 : 0), 5, 5);
			if (off) raw(g, "#1b1c24", cx + 12, F - 20, 4, 7);
		}
		drawHead2(g, L, cx - 10, H, { shut: o.shut, mouth: o.mouth || "smile", look: o.look || 0, phones: o.phones, mood: o.mood });
	}
	/** Закончил: сидит на диване с кофе. */
	function drawSit(g, L, cx, B, t, music) {
		const n = t + L.beat, sip = n % 60 > 50, hy = B - 41, ty = B - 20;
		raw(g, L.pants, cx - 8, B - 2, 7, 28); raw(g, L.pants, cx + 1, B - 2, 7, 28); raw(g, "rgba(0,0,0,.2)", cx - 8, B - 2, 1, 26); raw(g, L.pants, cx + 5, B - 1, 2, 25); raw(g, L.pants, cx - 1, B, 3, 10);
		const sc = L.shoe || "#1d1a20"; raw(g, sc, cx - 10, B + 25, 9, 4); raw(g, sc, cx + 1, B + 25, 9, 4); raw(g, "#454456", cx - 9, B + 25, 6, 1); raw(g, "#454456", cx + 2, B + 25, 6, 1);
		drawTop(g, L, cx, ty, 27);
		const my = sip ? ty - 12 : ty + 13;
		limb(g, L.wear[0], cx - 11, ty + 5, cx - 8, my + 4, 5); limb(g, L.wear[0], cx + 11, ty + 5, cx + 8, my + 4, 5);
		drawHead2(g, L, cx - 10, hy, { shut: sip || n % 37 === 0, mouth: sip ? "open" : "smile", phones: music });
		mug(g, cx - 5, my, 9, 9); hand(g, L, cx - 10, my + 4, 6, 5); hand(g, L, cx + 4, my + 4, 6, 5);
		if (!sip) for (let i = 0; i < 3; i++) raw(g, `rgba(255,255,255,${.35 - i * .1})`, cx - 1 + ((n >> 2) + i) % 2, my - 3 - i * 2, 1, 1);
	}

	/* ---------- вещи ---------- */
	/** Мягкая тень: три вложенные полосы вместо одной плоской. */
	const shade = (g, x, y, w, h, k = 1) => { for (let i = 0; i < 3; i++) px(g, `rgba(22,12,20,${.11 * k})`, x + i, y + (i >> 1), w - i * 2, h - i); };
	function plant(g, x, y, big) {
		const a = "#3f8a5b", b = "#2b6846", c = "#6cbc85";
		const n = big ? 9 : 5, w = big ? 10 : 6, h = big ? 9 : 4;
		if (big) shade(g, x - 9, y + h - 2, 20, 4);
		for (let i = 0; i < n; i++) {
			const k = (i - (n - 1) / 2) / n * 2, len = (big ? 18 : 8) * (1 - Math.abs(k) * .35);
			for (let s = 0; s < len; s++) { const bend = k * s * (.35 + s / len * .55); px(g, s > len * .62 ? c : i % 2 ? a : b, Math.round(x + bend), Math.round(y - s), s > len * .35 && s < len * .9 ? 2 : 1); }
		}
		px(g, "#cfc3b4", x - w / 2, y, w, h); px(g, "#ece3d6", x - w / 2, y, w, 1); px(g, "#a4968a", x + w / 2 - 2, y + 1, 2, h - 1); px(g, "#8d8077", x - w / 2 + 1, y + h - 1, w - 1, 1);
	}
	function books(g, x, y, w, seed) {
		const cols = ["#b5604a", "#d8a95a", "#517f90", "#6d608f", "#ddd6c8", "#54876a", "#8c4f60"];
		for (let i = 0, at = 0; at < w - 1; i++) { const bw = 1 + Math.floor(rnd(seed + i) * 2.4), h = 6 + Math.floor(rnd(seed + i * 3) * 3); if (rnd(seed + i * 7) > .12) { px(g, cols[Math.floor(rnd(seed + i * 5) * 7)], x + at, y - h, Math.min(bw, w - at), h); px(g, "rgba(255,255,255,.25)", x + at, y - h, 1, 1); px(g, "rgba(0,0,0,.18)", x + at, y - 2, Math.min(bw, w - at), 1); } at += bw; }
	}
	function desk(g, x, y, seed) {
		// x — центр, y — пол под передним краем
		const w = 52, l = x - 26, top = y - 17, kind = seed % 4;
		shade(g, l - 1, y - 3, w + 3, 6, 1.5);
		// столешница из светлого дуба, перед — синяя панель в тон стене: стол не сливается с полом
		px(g, "#d6ab7b", l, top, w, 6); px(g, "#efca9b", l, top, w, 1); px(g, "#c4966a", l + 5, top + 2, 15, 1); px(g, "#c4966a", l + 29, top + 4, 17, 1); px(g, "#a67a50", l, top + 5, w, 1);
		px(g, "#454c68", l + 1, top + 6, w - 2, 9); px(g, "#59617f", l + 1, top + 6, w - 2, 1); px(g, "#363c55", l + 1, top + 14, w - 2, 1);
		px(g, "#3b425b", l + 17, top + 7, 1, 7); px(g, "#3b425b", l + 34, top + 7, 1, 7);
		px(g, "#272a37", l + 2, top + 15, 3, 3); px(g, "#272a37", l + w - 5, top + 15, 3, 3);
		if (kind === 0) plant(g, l + 6, top - 1, false);
		else if (kind === 1) { px(g, "#f2ede2", l + 3, top + 1, 9, 3); px(g, "#c9c1b2", l + 3, top + 3, 9, 1); px(g, "#d9775a", l + 4, top - 1, 7, 2); px(g, "#f0a183", l + 4, top - 1, 7, 1); }
		else if (kind === 2) { px(g, "#23262f", l + 5, top + 2, 6, 1); px(g, "#4a5060", l + 7, top - 9, 1, 11); px(g, "#f2b33d", l + 5, top - 12, 8, 3); px(g, "#ffd277", l + 5, top - 12, 8, 1); px(g, "#ffedc0", l + 6, top - 9, 6, 1); }
		else { px(g, "#2c2f3b", l + 4, top - 6, 7, 7); px(g, "#89b7cf", l + 5, top - 5, 5, 3); px(g, "#6c9a6f", l + 5, top - 3, 5, 2); px(g, "#454a5a", l + 6, top + 1, 3, 1); }
		px(g, "#f4f0e8", x + 17, top - 1, 4, 4); px(g, "#cbc4b7", x + 20, top, 2, 2); px(g, "#6b4630", x + 17, top - 1, 4, 1);
	}
	function laptop(g, x, y, glow) {
		// Ноутбук ниже лица и уже: руки человека видны по бокам.
		px(g, "rgba(40,20,10,.28)", x - 10, y + 5, 20, 1);
		px(g, "#9aa0af", x - 9, y + 3, 18, 2); px(g, "#737988", x - 9, y + 4, 18, 1);
		px(g, "#c9cedb", x - 7, y - 4, 14, 8); px(g, "#eef0f6", x - 7, y - 4, 14, 1); px(g, "#dde1ea", x - 7, y - 3, 1, 7); px(g, "#a7adbc", x + 6, y - 3, 1, 7); px(g, "#b4bac8", x - 7, y + 3, 14, 1);
		px(g, glow, x - 1, y - 1, 3, 3); px(g, "rgba(255,255,255,.6)", x - 1, y - 1, 1, 1);
	}
	function chair(g, x, y) {
		shade(g, x - 9, y - 6, 18, 4); const cy = y - 34;
		px(g, "#262935", x - 8, cy + 6, 16, 15); px(g, "#3a3f50", x - 7, cy + 5, 14, 2); px(g, "#1d202a", x - 5, cy + 9, 10, 8); px(g, "#2f3342", x - 5, cy + 11, 10, 1); px(g, "#2f3342", x - 5, cy + 14, 10, 1);
	}

	/* ---------- комната ---------- */
	const phase = (hour) => (hour < 6.5 || hour >= 19 ? "night" : hour < 8 || hour >= 16.5 ? "dusk" : "day");
	function sky(g, x, y, w, h, hour) {
		const night = phase(hour) === "night", dusk = phase(hour) === "dusk";
		const stops = night ? ["#0c1230", "#1c2654", "#443f78"] : dusk ? ["#46508f", "#cf7a80", "#fbbd74"] : ["#6aa5dd", "#a3cdee", "#e3f0f3"];
		const n = Math.ceil(h / 2);
		for (let i = 0; i < n; i++) { const k = i / (n - 1) * 2, j = Math.min(1, Math.floor(k)); px(g, mix(stops[j], stops[j + 1], k - j), x, y + i * 2, w, 2); }
		if (night) for (let i = 0; i < w / 6; i++) px(g, `rgba(255,255,255,${.2 + rnd(i) * .6})`, x + Math.floor(rnd(i + 50) * w), y + Math.floor(rnd(i + 90) * h * .5));
		if (night) { const mx = x + Math.floor(w * .74), my = y + 4; px(g, "#f3ecd2", mx + 1, my, 5, 7); px(g, "#f3ecd2", mx, my + 1, 7, 5); px(g, "#d8cfae", mx + 2, my + 2, 2, 2); }
		if (dusk) { const mx = x + Math.floor(w * .62), my = y + h - 20; px(g, "#ffe3a3", mx + 1, my, 9, 11); px(g, "#ffe3a3", mx, my + 1, 11, 9); px(g, "rgba(255,227,163,.25)", mx - 3, my + 4, 17, 3); }
		for (const [row, col, lit, min, max, thr] of night ? [[1, "#222b57", "#c99c5e", .2, .5, .72], [2, "#161d40", "#f2c67c", .1, .38, .62]] : dusk ? [[1, "#a26a86", "#ffd9a0", .2, .5, .78], [2, "#5e4570", "#ffdf9f", .1, .38, .66]] : [[1, "#a9c2d6", "#bdd2e2", .2, .5, .5], [2, "#809cb7", "#b9cfe0", .1, .38, .5]]) {
			for (let bx = 0, i = 0; bx < w; i++) {
				const bw = 7 + Math.floor(rnd(i * row + row * 31) * 10), bh = Math.round(h * (min + rnd(i * 3 + row * 17) * (max - min)));
				px(g, col, x + bx, y + h - bh, Math.min(bw, w - bx), bh); px(g, "rgba(255,255,255,.10)", x + bx, y + h - bh, 1, bh);
				if (rnd(i * 5 + row) > .75 && bx + 3 < w) px(g, col, x + bx + (bw >> 1), y + h - bh - 3, 1, 3);
				for (let wy = 2; wy < bh - 1; wy += 3) for (let wx = 2; wx < bw - 1; wx += 2) if (bx + wx < w && rnd(i * 91 + wy * 7 + wx * 13 + row) > thr) px(g, lit, x + bx + wx, y + h - bh + wy);
				bx += bw + (rnd(i + row * 9) > .7 ? 2 : 0);
			}
		}
	}
	function mix(a, b, k) {
		const f = (s, i) => parseInt(s.slice(1 + i * 2, 3 + i * 2), 16);
		return "rgb(" + [0, 1, 2].map((i) => Math.round(f(a, i) + (f(b, i) - f(a, i)) * k)).join(",") + ")";
	}
	/** Где что стоит. Низкая комната — два ряда столов и диван, высокая — ещё ряды, кухня и дверь. */
	function layout(W, H) {
		// в высокой комнате стена и окно растут, чтобы между рядами не оставалось пустого пола
		const big = H > 170, rows = big ? Math.max(2, Math.min(3, 1 + Math.floor((H - 142) / 54))) : H >= 90 ? 2 : 1, more = big ? Math.max(0, Math.min(30, Math.round(((H - 142) / (rows - 1) - 56) * .55))) : 0;
		const wall = big ? 76 + more : H - 62, side = big ? 128 : 104, left = big ? 20 : 12, zone = W - side - left;
		const cols = Math.max(2, Math.floor(zone / (big ? 72 : 82))), pitch = zone / cols, seats = [], sofa = W - 60;
		for (let r = 0; r < rows; r++) {
			const y = big ? wall + 46 + Math.round(r * (H - wall - 66) / Math.max(1, rows - 1)) : rows === 1 ? H - 6 : r ? H - 2 : H - 34, odd = r % 2;
			for (let i = 0; i < cols - (odd && !big ? 1 : 0); i++) seats.push({ x: Math.round(left + pitch * (i + (odd && !big ? 1 : .5)) - (pitch > 84 ? 8 : 4)), y, seed: i * 5 + r * 3 + 1, row: r });
		}
		const floor = wall + 32, sofas = [-22, 0, 22].map((d) => ({ x: sofa + d, y: floor, sofa: true }));
		const bar = big && H - 34 >= wall + 98 ? { x: W - 104, y: Math.min(H - 34, wall + 104), w: 88 } : null;
		if (bar) for (const d of [12, 34, 56, 78]) sofas.push({ x: bar.x + d, y: bar.y + 33, stand: true });
		return { W, H, wall, big, seats, sofas, sofa, bar, door: big ? { x: 27, y: wall + 8 } : { x: -12, y: H - 3 }, win: big ? [56, 8, W - 196, 47 + more] : [10, 5, W - 128, wall - 18], cat: { x: sofa - (big ? 30 : 33), y: big ? wall + 60 : H - 7 } };
	}
	function floorOf(g, L) {
		const { W, H, wall } = L;
		// спокойный дуб: доски отличаются чуть-чуть, швы тонкие — пол не спорит с людьми
		for (let y = wall, k = 0; y < H; k++) {
			const h = 6 + Math.min(4, Math.floor(k * .7));
			for (let x = -Math.floor(rnd(k) * 50), i = 0; x < W; i++) { const len = 44 + Math.floor(rnd(k * 13 + i) * 40), s = rnd(k * 29 + i * 3); px(g, mix("#94704f", "#a27c58", s), x, y, len, h); px(g, "rgba(48,26,14,.16)", x + len - 1, y, 1, h); if (s > .62) px(g, "rgba(60,30,15,.07)", x + 8, y + (h >> 1), Math.floor(len * .5), 1); x += len; }
			px(g, "rgba(255,226,180,.07)", 0, y, W, 1); px(g, "rgba(48,26,14,.17)", 0, y + h - 1, W, 1);
			y += h;
		}
		for (let i = 0; i < 9; i++) px(g, `rgba(24,14,26,${.26 - i * .028})`, 0, wall + i, W, 1);
	}
	function room(L, hour) {
		const c = canvasOf(Math.ceil(L.W * S), Math.ceil(L.H * S)), g = c.getContext("2d"), { W, H, wall } = L, day = phase(hour);
		for (let y = 0; y < wall; y++) px(g, mix("#434963", "#555c79", y / wall), 0, y, W, 1);
		// панель понизу стены
		const panel = wall - (L.big ? 15 : 9);
		px(g, "#3a405a", 0, panel, W, wall - panel); px(g, "#6d7593", 0, panel, W, 1); for (let x = 4; x < W; x += 22) px(g, "#31364d", x, panel + 2, 1, wall - panel - 4);
		// окно во всю стену над столами
		const [wx, wy, ww, wh] = L.win, n = Math.max(3, Math.round(ww / 66));
		px(g, "#20232f", wx - 2, wy - 2, ww + 4, wh + 4); px(g, "#3a3f54", wx - 2, wy - 2, ww + 4, 1);
		sky(g, wx, wy, ww, wh, hour);
		for (let i = 0; i < n; i++) { const sx = wx + Math.round(ww * i / n), sw = Math.round(ww / n); for (let k = 0; k < wh / 2; k++) { px(g, "rgba(255,255,255,.055)", sx + 12 + Math.floor(k * 1.1), wy + wh - 1 - k * 2, 7, 2); if (sw > 50) px(g, "rgba(255,255,255,.04)", sx + 23 + Math.floor(k * 1.1), wy + wh - 1 - k * 2, 3, 2); } }
		for (let i = 1; i < n; i++) { const mx = wx + Math.round(ww * i / n); px(g, "#262a39", mx - 1, wy, 2, wh); px(g, "#454b63", mx - 1, wy, 1, wh); }
		px(g, "#262a39", wx, wy + Math.round(wh * .27), ww, 1);
		px(g, "#8b92ad", wx - 4, wy + wh + 2, ww + 8, 2); px(g, "#b4bad0", wx - 4, wy + wh + 2, ww + 8, 1); px(g, "#2f3449", wx - 4, wy + wh + 4, ww + 8, 1);
		plant(g, wx + 8, wy + wh - 2, false); books(g, wx + ww - 30, wy + wh + 2, 18, 5); if (L.big) { plant(g, wx + Math.round(ww * .47), wy + wh - 2, false); books(g, wx + Math.round(ww * .3), wy + wh + 2, 14, 23); }
		// полки справа
		const shelf = (x, y, w, seed) => { px(g, "rgba(20,14,26,.25)", x + 1, y + 3, w, 1); px(g, "#b98658", x, y, w, 2); px(g, "#dba877", x, y, w, 1); px(g, "#7b5436", x, y + 2, w, 1); books(g, x + 2, y, Math.round(w * .55), seed); };
		shelf(W - 50, L.big ? 26 : 19, 42, 11); plant(g, W - 15, L.big ? 22 : 15, false);
		if (L.big) { shelf(W - 50, 44, 42, 37); px(g, "#f0ede6", W - 19, 38, 6, 6); px(g, "#d9775a", W - 18, 39, 4, 4); }
		px(g, "#2c3044", 0, wall - 2, W, 2);
		floorOf(g, L);
		// свет из окон ложится на пол
		if (day !== "night") for (let i = 0; i < n; i++) { const sx = wx + Math.round(ww * i / n) + 4, sw = Math.round(ww / n) - 8, len = Math.min(L.big ? 74 : 50, H - wall); for (let k = 0; k < len; k++) px(g, `rgba(${day === "dusk" ? "255,176,104" : "255,238,205"},${(.17 * (1 - k / len)).toFixed(3)})`, sx + Math.floor(k * .55), wall + k, sw, 1); }
		// ковёр
		const rx = L.sofa - 46, rw = 92, ry = L.big ? wall + 26 : H - 28, rh = L.big ? 42 : 24;
		px(g, "rgba(24,14,20,.2)", rx + 1, ry + 1, rw, rh); px(g, "#d9c9ab", rx, ry, rw, rh); px(g, "#b4654e", rx + 2, ry + 2, rw - 4, rh - 4); px(g, "#d2bf9f", rx + 3, ry + 3, rw - 6, rh - 6);
		for (let yy = ry + 6; yy < ry + rh - 5; yy += 5) for (let i = 0; i < rw - 14; i += 6) px(g, "#bda785", rx + 7 + i + (yy % 2) * 3, yy, 1, 1);
		for (let i = 0; i < rw; i += 3) { px(g, "#e9dcc3", rx + i, ry - 1, 1, 1); px(g, "#e9dcc3", rx + i, ry + rh, 1, 1); }
		// диван у стены
		const sx = L.sofa - 37, sy = wall - 9;
		shade(g, sx - 6, sy + 28, 86, 6, 1.6);
		px(g, "#3f706d", sx, sy, 74, 17); px(g, "#6a9f98", sx, sy, 74, 1); px(g, "#52867f", sx, sy + 1, 74, 2);
		for (const d of [24, 49]) { px(g, "#325b5b", sx + d, sy + 2, 1, 14); px(g, "#52867f", sx + d + 1, sy + 3, 1, 12); }
		px(g, "#4f837d", sx + 2, sy + 16, 70, 8); px(g, "#74aaa2", sx + 2, sy + 16, 70, 1); for (const d of [25, 48]) px(g, "#325b5b", sx + d, sy + 17, 1, 6);
		px(g, "#2d5150", sx, sy + 24, 74, 5); for (const d of [-5, 71]) { px(g, "#447671", sx + d, sy + 8, 8, 21); px(g, "#74aaa2", sx + d, sy + 8, 8, 1); px(g, "#52867f", sx + d, sy + 9, 8, 1); px(g, "#325b5b", sx + d + 7, sy + 10, 1, 19); }
		px(g, "#2a1c18", sx - 3, sy + 29, 3, 2); px(g, "#2a1c18", sx + 74, sy + 29, 3, 2);
		px(g, "#d99a3c", sx + 4, sy + 7, 9, 9); px(g, "#f3c568", sx + 4, sy + 7, 9, 1); px(g, "#b67c2b", sx + 12, sy + 8, 1, 8); px(g, "#e9e1d3", sx + 62, sy + 8, 8, 8); px(g, "#fffaf0", sx + 62, sy + 8, 8, 1);
		// торшер
		shade(g, W - 17, wall + 23, 12, 4); px(g, "#23262f", W - 11, wall - 22, 1, 46); px(g, "#3c4150", W - 14, wall + 24, 7, 2); px(g, "#ffd98c", W - 16, wall - 30, 11, 8); px(g, "#fff0c4", W - 14, wall - 29, 6, 6); px(g, "#d9a24a", W - 16, wall - 23, 11, 1);
		plant(g, W - 112, wall + 6, true);
		if (L.big) {
			plant(g, 12, H - 14, true);
			// дверь: отсюда приходят новые чаты и сюда уходят закрытые
			px(g, "#20232f", 12, 14, 30, wall - 14); px(g, "#5c6480", 12, 14, 30, 1); px(g, "#b07b4d", 14, 16, 26, wall - 16); px(g, "#c99361", 14, 16, 26, 1); px(g, "#93643c", 39, 16, 1, wall - 16);
			px(g, "#2a3550", 18, 21, 18, 22); px(g, "#4d6f96", 19, 22, 16, 20); px(g, "rgba(255,255,255,.22)", 21, 22, 3, 20); px(g, "#93643c", 18, 49, 18, 19); px(g, "#a87247", 19, 50, 16, 17); px(g, "#f2c55d", 35, 46, 2, 4);
			for (let i = 0; i < 9; i++) px(g, i % 2 ? "#59617f" : "#6b7492", 11 - (i >> 1), wall + 3 + i, 32 + (i >> 1) * 2, 1);
		}
		for (const s of L.seats) chair(g, s.x, s.y);
		return c;
	}
	/** Кухонная стойка: сюда уходят, когда диван занят. */
	function kitchen(g, L, t, busy) {
		const { x, y, w } = L.bar;
		shade(g, x - 2, y + 12, w + 5, 6, 1.6);
		px(g, "#efe9de", x, y - 6, w, 5); px(g, "#fffdf7", x, y - 6, w, 1); px(g, "#b9b0a1", x, y - 2, w, 1);
		px(g, "#7a5839", x + 1, y - 1, w - 2, 15); for (let i = 0; i < 4; i++) { px(g, "#94704b", x + 3 + i * 21, y + 1, 19, 11); px(g, "#a9835b", x + 3 + i * 21, y + 1, 19, 1); px(g, "#e5c88f", x + 11 + i * 21, y + 3, 4, 1); }
		px(g, "#2a2d3a", x + 5, y - 20, 16, 15); px(g, "#454a5e", x + 5, y - 20, 16, 2); px(g, "#15171f", x + 8, y - 13, 10, 7); px(g, "#e9e4da", x + 11, y - 9, 4, 3); px(g, t % 14 < 7 ? "#6fe3a4" : "#3f7f60", x + 18, y - 17); px(g, "#d9775a", x + 7, y - 17, 3, 1);
		if (busy) for (let i = 0; i < 3; i++) px(g, `rgba(255,255,255,${.4 - i * .11})`, x + 12 + ((t >> 2) + i) % 2, y - 11 - i * 2);
		for (const [i, col] of [[28, "#f4f0e8"], [34, "#d9775a"], [40, "#5b86b8"]]) { px(g, col, x + i, y - 10, 4, 4); px(g, "rgba(0,0,0,.18)", x + i + 3, y - 9, 1, 3); }
		px(g, "#c9b391", x + 52, y - 8, 14, 2); px(g, "#d8483e", x + 54, y - 11, 4, 3); px(g, "#e9a63d", x + 58, y - 11, 4, 3); px(g, "#79b05a", x + 61, y - 10, 4, 2); plant(g, x + w - 8, y - 10, false);
	}
	function table(g, L) {
		const x = L.sofa, y = L.big ? L.wall + 50 : L.H - 10;
		shade(g, x - 20, y + 4, 41, 5, 1.3); px(g, "#33303c", x - 17, y, 2, 7); px(g, "#33303c", x + 15, y, 2, 7);
		px(g, "#d6ab7b", x - 20, y - 3, 40, 4); px(g, "#efca9b", x - 20, y - 3, 40, 1); px(g, "#9c7148", x - 20, y + 1, 40, 1);
		px(g, "#f2ede2", x - 13, y - 4, 10, 2); px(g, "#517f90", x - 12, y - 5, 9, 1); px(g, "#f4f0e8", x + 6, y - 6, 4, 4); px(g, "#6b4630", x + 6, y - 6, 4, 1);
	}
	/** Кот студии: спит на ковре, изредка шевелит хвостом и ушами. */
	function cat(g, x, y, t) {
		const c = "#e39a4f", l = "#f6bd7c", d = "#b87333", breath = (t >> 3) % 6 === 0 ? 1 : 0, tail = t % 70 < 12 ? (t >> 1) % 2 : 0;
		shade(g, x - 8, y - 1, 17, 3); px(g, c, x - 6, y - 6 - breath, 11, 6 + breath); px(g, c, x - 7, y - 4, 13, 4); px(g, l, x - 5, y - 6 - breath, 8, 1); px(g, d, x - 3, y - 6 - breath, 1, 2); px(g, d, x, y - 6 - breath, 1, 2); px(g, d, x + 3, y - 5, 1, 2);
		px(g, c, x + 3, y - 6, 6, 5); px(g, l, x + 3, y - 6, 6, 1); px(g, c, x + 3, y - 8, 2, 2); px(g, c, x + 7, y - 8 - (t % 97 < 3 ? 1 : 0), 2, 2); px(g, d, x + 4, y - 4, 1, 1); px(g, d, x + 7, y - 4, 1, 1); px(g, "#fbe3c4", x + 5, y - 3, 2, 2);
		px(g, d, x - 9, y - 2 - tail, 3, 2); px(g, c, x - 10, y - 3 - tail, 2, 2);
	}
	function lightOf(L, hour) {
		const now = phase(hour), night = now === "night", dusk = now === "dusk";
		const cw = Math.ceil(L.W * S), ch = Math.ceil(L.H * S);
		const c = canvasOf(cw, ch), g = c.getContext("2d");
		px(g, night ? "#8f91bf" : dusk ? "#ccb0b6" : "#f2eff4", 0, 0, L.W, L.H);
		g.globalCompositeOperation = "lighter";
		const glow = (x, y, r, col, k) => { const a = g.createRadialGradient(x * S, y * S, 0, x * S, y * S, r * S); a.addColorStop(0, col); a.addColorStop(1, "rgba(0,0,0,0)"); g.globalAlpha = k; g.fillStyle = a; g.fillRect(0, 0, cw, ch); g.globalAlpha = 1; };
		if (night || dusk) { const k = night ? .95 : .4; glow(L.W - 11, L.wall - 20, 104, "#dc9a4e", k); for (const s of L.seats) if (s.seed % 4 === 2) glow(s.x - 17, s.y - 20, 46, "#c98a44", k * .7); for (let x = 60; x < L.W - 100; x += 120) glow(x, -6, 118, "#94724e", k * .7); if (L.bar) glow(L.bar.x + 44, L.bar.y - 20, 80, "#c98d4d", k * .8); }
		// окно и табло светятся сами
		g.globalCompositeOperation = "source-over"; if (now !== "day") { px(g, night ? "#d6d6ea" : "#f3e6e2", ...L.win); px(g, "#fff", L.W - 110, L.big ? 12 : 7, 48, 24); }
		// края чуть темнее середины
		g.globalCompositeOperation = "multiply"; const v = g.createRadialGradient(cw / 2, ch * .55, ch * .5, cw / 2, ch * .55, cw * .62); v.addColorStop(0, "#fff"); v.addColorStop(1, "#c9c2d2"); g.fillStyle = v; g.fillRect(0, 0, cw, ch);
		return c;
	}

	/* ---------- кот ---------- */
	/** Чистый выбор: кто из ждущих ждёт дольше всех. Равное время решает номер чата. */
	function catPick(list) {
		let best = null;
		for (const a of list || []) {
			if (a.state !== "waiting" && a.pose !== "waiting") continue;
			if (a.seated === false || a.place === null) continue;
			const t = Number(a.waitingSince !== undefined ? a.waitingSince : a.waiting_since) || 0;
			if (!best || t < best.waitingSince || (t === best.waitingSince && String(a.id) < String(best.id))) best = { id: a.id, waitingSince: t };
		}
		return best;
	}
	const CAT_SPEED = 2.4;
	function catLane(L) {
		const ys = [...new Set(L.seats.map((s) => s.y))].sort((a, b) => a - b);
		return (ys[1] !== undefined ? ys[1] : ys[0] || L.H - 20) - 18;
	}
	function boxesHit(a, b) { return a[2] > b[0] && a[0] < b[2] && a[3] > b[1] && a[1] < b[3]; }
	/** Место кота рядом с чатом: сбоку от стола, а если тесно — на краю стола. */
	function catSpot(s, L, labelHalf) {
		const obstacles = [], solids = [], lane = catLane(L);
		for (const q of L.seats) {
			solids.push([q.x - 26, q.y - 17, q.x + 26, q.y + 2], [q.x - 7.5, q.y - 47, q.x + 7.5, q.y + 1]);
			obstacles.push(...solids.slice(-2), [q.x - labelHalf, q.y - 11.5, q.x + labelHalf, q.y + 0.5]);
		}
		const base = Math.max(labelHalf, 26) + 7;
		for (const [dx, dy] of [[base, 0], [-base, 0], [17, -17], [-17, -17]]) {
			const bx = s.x + dx, by = s.y + dy, box = [bx - 6.5, by - 18, bx + 6.5, by];
			if (box[0] < 1 || box[2] > L.W - 1 || box[1] < 0 || box[3] > L.H + 0.5) continue;
			if (obstacles.some((o) => boxesHit(o, box))) continue;
			const walkBox = [bx - 6.5, Math.min(lane, by), bx + 6.5, Math.max(lane, by)];
			if (solids.some((o) => boxesHit(o, walkBox))) continue;
			return { x: bx, y: by, onDesk: dy !== 0 };
		}
		return { x: s.x + base, y: s.y, onDesk: false };
	}
	function catRoute(from, goal, L) {
		const lane = catLane(L), ys = L.seats.map((s) => s.x), maxRight = Math.max(...ys) + 26;
		const limit = L.bar ? L.bar.x - 8 : Math.min(L.W - 8, L.sofa - 44);
		const corridor = maxRight + Math.max(8, (limit - maxRight) / 2);
		const pts = [{ x: from.x, y: from.y }];
		const add = (x, y) => { const p = pts[pts.length - 1]; if (Math.abs(p.x - x) > 0.6 || Math.abs(p.y - y) > 0.6) pts.push({ x, y }); };
		if (from.x > maxRight + 5) { add(corridor, from.y); add(corridor, lane); }
		else add(from.x, lane);
		add(goal.x, lane); add(goal.x, goal.y);
		let total = 0;
		for (let i = 1; i < pts.length; i++) { pts[i].d = Math.hypot(pts[i].x - pts[i - 1].x, pts[i].y - pts[i - 1].y); total += pts[i].d; }
		return { pts, total: Math.max(1, total) };
	}
	function drawCatSleep(g, cx, by, t) {
		const c = "#e39a4f", l = "#f6bd7c", d = "#b87333", w = "#fbe9d0", breath = (t >> 3) % 6 === 0 ? 1 : 0, tail = t % 70 < 12 ? (t >> 1) % 2 : 0;
		raw(g, "rgba(22,12,20,.20)", cx - 17, by - 2, 34, 3);
		raw(g, d, cx - 16, by - 12 - breath, 27, 11 + breath); raw(g, c, cx - 15, by - 13 - breath, 25, 10 + breath); raw(g, l, cx - 11, by - 13 - breath, 13, 2);
		for (const [x, y, h] of [[-9, -10, 4], [-4, -9, 5], [1, -10, 4]]) raw(g, d, cx + x, by + y - breath, 2, h);
		raw(g, c, cx + 3, by - 17, 13, 13); raw(g, l, cx + 5, by - 17, 9, 3); raw(g, d, cx + 14, by - 13, 2, 8);
		raw(g, c, cx + 3, by - 21, 4, 5); raw(g, c, cx + 13, by - 21 - (t % 97 < 3 ? 1 : 0), 4, 5); raw(g, "#e58f86", cx + 4, by - 19, 2, 2); raw(g, "#e58f86", cx + 14, by - 19, 2, 2);
		raw(g, "#6b4028", cx + 6, by - 11, 3, 1); raw(g, "#6b4028", cx + 11, by - 11, 3, 1); raw(g, "#e58f86", cx + 9, by - 9, 2, 2); raw(g, w, cx + 8, by - 6, 4, 3);
		raw(g, d, cx + 4, by - 15, 2, 1); raw(g, d, cx + 8, by - 16, 1, 2); raw(g, d, cx + 12, by - 15, 2, 1);
		raw(g, w, cx - 15, by - 3, 6, 2); raw(g, w, cx - 10, by - 4, 5, 2);
		raw(g, d, cx - 20, by - 2 - tail, 4, 2); raw(g, c, cx - 22, by - 4 - tail, 3, 3);
	}
	function drawCatSit(g, cx, by, face, t, blink, look) {
		const c = "#e39a4f", l = "#f6bd7c", d = "#b87333", w = "#fbf0dd", dark = "#3a2a24", pink = "#e58f86", green = "#9ccf6a";
		const R = (col, u, y, ww, hh) => raw(g, col, Math.round(face < 0 ? cx - u - ww : cx + u), Math.round(y), ww, hh);
		raw(g, "rgba(22,12,20,.18)", cx - 11, by - 2, 23, 3);
		for (const [u, dy] of [[-4, 0], [-6, -1], [-8, -3], [-10, -5], [-10, -8], [-9, -10]]) R(d, u, by + dy - 3, 3, 3); R(l, -9, by - 13, 2, 2);
		const sway = t % 80 < 16 ? (t >> 1) % 2 : 0; R(d, -9, by - 14 - sway, 2, 3);
		R(c, -8, by - 13, 12, 12); R(d, -8, by - 2, 12, 2); R(l, -6, by - 13, 8, 2); R(w, 0, by - 8, 5, 7);
		for (const [u, y] of [[-6, by - 10], [-4, by - 8], [-6, by - 6]]) R(d, u, y, 2, 1);
		R(w, 1, by - 4, 3, 4); R(w, 4, by - 4, 3, 4);
		const hy = by - 24;
		R(c, 0, hy, 11, 10); R(l, 2, hy + 1, 7, 2); R(d, 0, hy + 8, 11, 2);
		R(c, 1, hy - 4, 3, 5); R(c, 9, hy - 4, 3, 5); R(pink, 2, hy - 2, 1, 2); R(pink, 10, hy - 2, 1, 2);
		R(w, 2, hy + 5, 8, 5); R(pink, 6, hy + 6, 2, 2);
		if (blink) { R(dark, 3, hy + 3, 2, 1); R(dark, 8, hy + 3, 2, 1); }
		else { const lk = look ? 1 : 0; R("#fff", 2, hy + 2, 3, 3); R("#fff", 7, hy + 2, 3, 3); R(green, 3 + lk, hy + 3, 2, 2); R(green, 8 + lk, hy + 3, 2, 2); R(dark, 3 + lk, hy + 4, 1, 1); R(dark, 8 + lk, hy + 4, 1, 1); R("#fff", 3 + lk, hy + 3, 1, 1); R("#fff", 8 + lk, hy + 3, 1, 1); }
		R(d, 3, hy + 1, 1, 2); R(d, 5, hy, 1, 2); R(d, 7, hy + 1, 1, 2);
		R("#f4e6d2", 11, hy + 6, 3, 1); R("#f4e6d2", 11, hy + 8, 3, 1);
		R("#d8483e", 1, hy + 10, 10, 2); R("#f2c55d", 5, hy + 11, 2, 2);
	}
	function drawCatWalk(g, cx, by, face, t) {
		const c = "#e39a4f", l = "#f6bd7c", d = "#b87333", w = "#fbf0dd", dark = "#3a2a24", pink = "#e58f86", green = "#9ccf6a", step = (t >> 1) % 2;
		const R = (col, u, y, ww, hh) => raw(g, col, Math.round(face < 0 ? cx - u - ww : cx + u), Math.round(y), ww, hh);
		raw(g, "rgba(22,12,20,.16)", cx - 12, by - 1, 24, 2);
		R(d, -12, by - 9 - (step ? 1 : 0), 3, 3); R(c, -14, by - 7, 3, 4);
		R(c, -10, by - 12, 16, 8); R(l, -8, by - 12, 10, 2); R(d, -10, by - 6, 16, 2);
		for (const u of [-6, -2, 2]) R(d, u, by - 12, 1, 3);
		R(c, 1, by - 6, 2, 6 - (step ? 1 : 0)); R(c, 4, by - 6, 2, 6); R(c, -8, by - 6 + (step ? 1 : 0), 2, 6 - (step ? 1 : 0)); R(c, -11, by - 6, 2, 6 - (step ? 1 : 0));
		R(w, 1, by - 1 - (step ? 1 : 0), 2, 2); R(w, 4, by - 1, 2, 2); R(w, -8, by - 1 + (step ? 1 : 0), 2, 2); R(w, -11, by - 1, 2, 2);
		R(c, 3, by - 20, 10, 9); R(l, 5, by - 20, 6, 2);
		R(c, 3, by - 24, 3, 5); R(c, 10, by - 24, 3, 5); R(pink, 4, by - 22, 1, 2); R(pink, 11, by - 22, 1, 2);
		R(w, 6, by - 14, 6, 4); R(pink, 11, by - 16, 2, 2);
		R("#fff", 5, by - 17, 2, 2); R("#fff", 9, by - 17, 2, 2); R(green, 5, by - 17, 2, 2); R(green, 9, by - 17, 2, 2); R(dark, 6, by - 16, 1, 1); R(dark, 10, by - 16, 1, 1);
		R(d, 5, by - 19, 1, 2); R(d, 8, by - 19, 1, 2); R("#f4e6d2", 12, by - 15, 3, 1);
		R("#d8483e", 4, by - 12, 8, 2); R("#f2c55d", 7, by - 11, 2, 2);
	}

	/* ---------- живая сцена ---------- */
	const TICK = 100;
	class Office {
		constructor(host) {
			this.host = host; this.canvas = canvasOf(1, 1); this.canvas.className = "office-canvas"; host.append(this.canvas);
			this.actors = new Map(); this.tick = 0; this.hover = null; this.hour = null; this.timer = 0; this.catState = null; this.labelMax = 96;
		}
		get labelHalf() { return this.labelMax / this.unit / 2; }
		catWaiting() {
			const list = [...this.actors.values()].map((a) => ({ id: a.id, pose: a.pose, waitingSince: a.waitingSince || 0, seated: !!(a.place && !a.goal && !a.place.sofa && !a.place.stand) }));
			return catPick(list);
		}
		catUpdate(instant) {
			const L = this.L; if (!L) return;
			const pick = this.catWaiting(), cs = this.catState || (this.catState = { at: { x: L.cat.x, y: L.cat.y }, mode: "sleep", target: null, path: null, walk: 0, face: -1, waited: 0 });
			let goal = { x: L.cat.x, y: L.cat.y }, mode = "sleep", face = cs.face;
			if (pick) {
				const a = this.actors.get(pick.id), s = a.place;
				goal = catSpot(s, L, this.labelHalf); goal.seat = s; mode = "sit"; face = goal.x >= s.x ? -1 : 1;
				cs.waited = Math.max(0, Date.now() - pick.waitingSince);
			} else cs.waited = 0;
			if (instant || this.still) { cs.at = { x: goal.x, y: goal.y }; cs.path = null; cs.mode = mode; cs.target = pick ? pick.id : null; cs.face = face; cs.goal = goal; return; }
			const changed = cs.target !== (pick ? pick.id : null);
			cs.target = pick ? pick.id : null;
			if (changed || (cs.goal && (Math.abs(cs.goal.x - goal.x) > 0.5 || Math.abs(cs.goal.y - goal.y) > 0.5))) {
				cs.goal = goal; cs.mode = mode; cs.face = face; cs.walk = 0;
				if (Math.abs(cs.at.x - goal.x) < 0.6 && Math.abs(cs.at.y - goal.y) < 0.6) cs.path = null; else cs.path = catRoute(cs.at, goal, L);
			}
			if (cs.path) {
				cs.walk += CAT_SPEED; const p = cs.at, at = this.along(cs.path, cs.walk);
				if (Math.abs(at.x - p.x) > 0.03) cs.face = at.x < p.x ? -1 : 1;
				cs.at = at;
				if (cs.walk >= cs.path.total) { cs.at = { x: goal.x, y: goal.y }; cs.path = null; cs.mode = mode; cs.face = face; }
			}
		}
		resize() {
			const dpr = root.devicePixelRatio || 1, w = this.host.clientWidth, h = this.host.clientHeight, k = Math.max(1, Math.round((h > 260 ? Math.max(1.7, Math.min(w / 340, h / 190)) : 1.7) * dpr));
			if (!w || !h) return false;
			const W = Math.ceil(w * dpr / k), H = Math.ceil(h * dpr / k), hour = this.hour === null ? new Date().getHours() + new Date().getMinutes() / 60 : this.hour, key = [W, H, Math.floor(hour * 2)].join();
			if (key !== this.key) {
				this.key = key; this.unit = k / dpr; this.canvas.width = Math.ceil(W * S); this.canvas.height = Math.ceil(H * S);
				this.canvas.style.width = W * this.unit + "px"; this.canvas.style.height = H * this.unit + "px";
				this.L = layout(W, H); this.bg = room(this.L, hour); this.light = lightOf(this.L, hour);
				this.front = canvasOf(Math.ceil(W * S), Math.ceil(H * S));
				for (const a of this.actors.values()) a.place = null;
				this.catState = null;
				this.seat();
			}
			return true;
		}
		set(list, o) {
			this.info = o || {}; const seen = new Set();
			for (const x of list) { seen.add(x.id); const a = this.actors.get(x.id); if (a) Object.assign(a, x); else this.actors.set(x.id, { ...x, desk: -1, place: null, fresh: this.lived }); if (a) a.gone = false; }
			for (const a of this.actors.values()) if (!seen.has(a.id)) { if (a.at && this.timer && !this.still) a.gone = true; else this.actors.delete(a.id); }
			if (list.length) this.lived = true;
			this.seat();
		}
		seat() {
			if (!this.L) return;
			const { seats, sofas, door } = this.L, order = seats.map((_, i) => i).sort((a, b) => (Math.abs(seats[a].x - this.L.W * .36) + (seats[a].y < this.L.H - 20 ? 0 : 60)) - (Math.abs(seats[b].x - this.L.W * .36) + (seats[b].y < this.L.H - 20 ? 0 : 60)));
			// кто уходит, сразу освобождает стол: иначе новому чату негде сесть
			const taken = new Set([...this.actors.values()].filter((a) => !a.gone).map((a) => a.desk).filter((d) => d >= 0 && d < seats.length));
			let rest = 0;
			for (const a of this.actors.values()) {
				if (a.desk < 0 || a.desk >= seats.length) { const free = order.find((i) => !taken.has(i)); a.desk = free === undefined ? -1 : free; taken.add(a.desk); }
				const goal = a.gone ? door : a.pose === "done" && rest < sofas.length ? sofas[rest++] : a.desk >= 0 ? seats[a.desk] : null;
				if (!a.place && goal && a.fresh && this.timer && !this.still) { a.place = door; a.at = { ...door }; }
				a.fresh = false;
				if (!a.place) a.place = goal; else if (goal && a.place !== goal && a.goal !== goal) { a.path = this.route(a.at || a.place, goal); a.walk = 0; a.goal = goal; }
			}
		}
		/** Дорога между столами: выйти в проход, пройти вдоль, свернуть к месту. */
		route(from, to) {
			const lane = Math.min(this.L.H - 1, Math.max(this.L.wall + 34, (to.sofa || from.sofa ? this.L.wall + 34 : Math.max(from.y, to.y) + 1))), pts = [{ x: from.x, y: from.y }];
			if (Math.abs(from.x - to.x) > 12) pts.push({ x: from.x, y: lane }, { x: to.x, y: lane });
			pts.push({ x: to.x, y: to.y });
			let total = 0; for (let i = 1; i < pts.length; i++) { pts[i].d = Math.hypot(pts[i].x - pts[i - 1].x, pts[i].y - pts[i - 1].y); total += pts[i].d; }
			return { pts, total: Math.max(1, total) };
		}
		along(path, d) {
			for (let i = 1; i < path.pts.length; i++) { const a = path.pts[i - 1], b = path.pts[i]; if (d <= b.d || i === path.pts.length - 1) { const k = b.d ? Math.min(1, d / b.d) : 1; return { x: a.x + (b.x - a.x) * k, y: a.y + (b.y - a.y) * k }; } d -= b.d; }
			return path.pts[0];
		}
		/** Подписи под людьми: места в CSS-пикселях. */
		tell() {
			if (!this.onSeats || !this.L) return;
			const u = this.unit, list = [];
			for (const a of this.actors.values()) if (a.place && !a.goal && !a.gone) list.push({ id: a.id, sofa: !!(a.place.sofa || a.place.stand), x: Math.round(a.place.x * u), y: Math.round((a.place.sofa ? this.L.wall + 26 : a.place.stand ? Math.min(a.place.y - 4, this.L.H - 5.5) : a.place.y - 5.5) * u) });
			const key = list.map((p) => p.id + p.x + "," + p.y + this.actors.get(p.id).pose).join();
			if (key !== this.told) { this.told = key; this.onSeats(list); }
		}
		settle() { for (const a of this.actors.values()) if (a.goal) { a.place = a.goal; a.goal = null; } this.tell(); this.draw(); }
		start() { if (!this.resize()) return; if (this.still) this.settle(); this.tell(); if (this.timer) { if (this.still) this.stop(); return; } this.draw(); if (this.still) return; this.timer = setInterval(() => { this.tick++; if (this.tick % 600 === 0) this.resize(); this.draw(); }, TICK); }
		stop() { clearInterval(this.timer); this.timer = 0; }
		/** Кто под мышью; координаты — от левого верхнего угла сцены в CSS-пикселях. */
		hit(x, y) {
			x /= this.unit; y /= this.unit; let best = null;
			for (const a of this.actors.values()) if (a.at && Math.abs(x - a.at.x) < 26 && y > a.at.y - 50 && y < a.at.y + 2 && (!best || a.at.y > best.at.y)) best = a;
			return best && best.id;
		}
		/** Спящий кот не нажимается; проснувшийся отвечает номером чата, за которым следит. */
		hitCat(x, y) {
			const cs = this.catState; if (!cs || !cs.target) return null;
			x /= this.unit; y /= this.unit;
			return Math.abs(x - cs.at.x) < 10 && y > cs.at.y - 22 && y < cs.at.y + 2 ? cs.target : null;
		}
		catPoint() { const cs = this.catState; return cs ? { x: cs.at.x * this.unit, y: cs.at.y * this.unit } : null; }
		catWaited() { return this.catState ? this.catState.waited : 0; }
		draw() {
			const g = this.canvas.getContext("2d"), L = this.L, t = this.tick, music = this.info && this.info.music;
			g.drawImage(this.bg, 0, 0);
			this.board(g);
			this.catUpdate(false);
			const cs = this.catState, catThing = { y: cs.path ? cs.at.y : cs.mode === "sleep" ? L.cat.y : cs.at.y + .4, draw: () => {
				const cx = P(cs.at.x), by = P(cs.at.y);
				if (cs.mode === "sleep" && !cs.path) drawCatSleep(g, cx, by, t);
				else if (cs.path) drawCatWalk(g, cx, by, cs.face, t);
				else drawCatSit(g, cx, by, cs.face, t, (t + 7) % 61 < 2, true);
			} };
			const things = [{ y: L.big ? L.wall + 56 : L.H - 2, draw: () => table(g, L) }, catThing], glows = [], marks = [], busy = new Map();
			for (const a of this.actors.values()) {
				if (!a.place) continue;
				const p = look(a.id), n = t + p.beat;
				if (a.goal) {
					const gone = ++a.walk * 4.2;
					a.at = this.along(a.path, gone);
					if (gone >= a.path.total) { a.place = a.goal; a.goal = null; if (a.gone) { this.actors.delete(a.id); continue; } this.tell(); }
					const { x, y } = a.at, st = 1 + (a.walk >> 1) % 2;
					things.push({ y: y + .5, draw: () => drawStand(g, p, P(x), P(y), { step: st, phones: music, n: t }) });
					continue;
				}
				a.at = { x: a.place.x, y: a.place.y };
				if (a.place.stand) {
					const { x, y } = a.place, sip = n % 60 > 48;
					things.push({ y, draw: () => drawStand(g, p, P(x), P(y), { mug: true, sip, shut: sip || n % 43 < 2, phones: music, n: t }) });
					marks.push([a, x, y - 36]); continue;
				}
				if (a.place.sofa) {
					const x = a.place.x, y = L.wall - 1;
					things.push({ y: L.wall + 8, draw: () => drawSit(g, p, P(x), P(y), t, music) });
					marks.push([a, x, y - 15]); continue;
				}
				busy.set(a.place, a);
			}
			if (L.bar) things.push({ y: L.bar.y + 14, draw: () => kitchen(g, L, t, [...this.actors.values()].some((a) => a.place && a.place.stand)) });
			for (const s of L.seats) {
				const a = busy.get(s), top = s.y - 17;
				things.push({ y: s.y, draw: () => {
					const p = a ? look(a.id) : null;
					if (a) drawSeat(g, p, P(s.x), P(s.y - 40), P(s.y - 17), a.pose, t, music, "body");
					desk(g, s.x, s.y, s.seed);
					const pose = a ? a.pose : "", col = pose === "waiting" ? "#ffc24b" : pose === "error" ? "#ff6a5c" : pose === "working" ? "#ff9d6b" : "#7c8296";
					laptop(g, s.x, top - 3, col);
					if (a) drawSeat(g, p, P(s.x), P(s.y - 40), P(s.y - 17), a.pose, t, music, "hands");
					for (let i = 0; a && i < Math.min(2, a.helpers || 0); i++) this.robot(g, s.x + (i ? -17 : 14), top - 3, t + i * 5);
				} });
				if (a) { if (a.pose === "working" || a.pose === "waiting") glows.push([P(s.x), P(top - 14), a.pose === "waiting" ? "#a8761e" : "#3d5f96"]); marks.push([a, s.x, top - (a.pose === "waiting" ? 34 : 27)]); }
			}
			things.sort((a, b) => a.y - b.y).forEach((o) => o.draw());
			g.globalCompositeOperation = "multiply"; g.drawImage(this.light, 0, 0);
			g.globalCompositeOperation = "lighter";
			for (const [x, y, c] of glows) { const rr = 17 * S, r = g.createRadialGradient(x, y, 0, x, y, rr); r.addColorStop(0, c); r.addColorStop(1, "rgba(0,0,0,0)"); g.globalAlpha = .34; g.fillStyle = r; g.fillRect(x - rr, y - rr, rr * 2, rr * 2); }
			g.globalAlpha = 1; g.globalCompositeOperation = "source-over";
			for (const [a, x, y] of marks) this.mark(g, a, x, y, t);
		}
		person(g, a, s, t, music) {
			const p = look(a.id), n = t + p.beat, x = s.x - 7, up = a.pose === "waiting" ? 7 : 0, top = s.y - 17;
			if (a.pose === "idle") { drawTorso(g, p, x, top - 7, 10, 0, 0); drawHead(g, p, x, top - 17, { shut: true }); return; }
			const typing = a.pose === "working", bob = typing ? (n % 26 < 2 ? 1 : 0) : 0, nod = music && n % 6 < 3 ? 1 : 0;
			drawTorso(g, p, x, top - 10 - up, 13 + up, typing && n % 4 < 2 ? 1 : 0, typing && n % 4 >= 2 ? 1 : 0);
			drawHead(g, p, x, top - 23 - up + bob + nod, { shut: n % 43 < 2, look: typing && n % 80 > 60 ? 1 : 0, mouth: a.pose === "waiting" && n % 10 < 5, phones: music });
		}
		arm(g, p, s, t) {
			const x = s.x + 8, y = s.y - 34, w = (t >> 2) % 2;
			px(g, p.wear[0], x - 1, y - 6, 3, 10); px(g, p.wear[2], x + 1, y - 6, 1, 10); px(g, p.wear[0], x + w, y - 10, 3, 5); px(g, p.skin[0], x + w, y - 14, 3, 4); px(g, p.skin[1], x + w + 2, y - 13, 1, 3);
		}
		robot(g, x, y, t) {
			const up = t % 8 < 4 ? 0 : 1; y -= up;
			px(g, "#d9dde8", x, y - 5, 7, 5); px(g, "#f5f7fb", x, y - 5, 7, 1); px(g, "#20242f", x + 1, y - 4, 5, 3); px(g, t % 23 < 2 ? "#20242f" : "#6fe3c0", x + 2, y - 3); px(g, t % 23 < 2 ? "#20242f" : "#6fe3c0", x + 4, y - 3); px(g, "#a4aaba", x + 3, y - 7, 1, 2); px(g, "#ff9d6b", x + 3, y - 8); px(g, "#a4aaba", x + 1, y, 2, 2); px(g, "#a4aaba", x + 4, y, 2, 2);
		}
		mark(g, a, x, y, t) {
			const hot = this.hover === a.id, up = (t >> 2) % 2;
			if (a.pose === "waiting" || a.pose === "error") {
				const c = a.pose === "waiting" ? "#ffc24b" : "#ff6a5c"; x = Math.round(x) - 14; y = Math.round(y) - 1 - up;
				px(g, c, x + 1, y - 9, 9, 11); px(g, c, x, y - 8, 11, 9); px(g, c, x + 7, y + 2, 3, 1); px(g, c, x + 8, y + 3, 2, 1);
				if (a.pose === "waiting") { px(g, "#3a2503", x + 4, y - 7, 3, 5); px(g, "#3a2503", x + 4, y - 1, 3, 2); } else for (let i = 0; i < 5; i++) { px(g, "#3d0a06", x + 3 + i, y - 6 + i); px(g, "#3d0a06", x + 7 - i, y - 6 + i); }
			} else if (a.pose === "idle") { const z = (t >> 3) % 3; px(g, "#c9cfe4", x + 9 + z, y + 6 - z * 3, 3, 1); px(g, "#c9cfe4", x + 10 + z, y + 7 - z * 3, 1, 1); px(g, "#c9cfe4", x + 9 + z, y + 8 - z * 3, 3, 1); }
			if (hot) for (let i = 0; i < 4; i++) px(g, "#fff", Math.round(x) + (a.pose === "waiting" || a.pose === "error" ? 11 : 0) - 3 + i, y - 6 + i - up, 7 - i * 2, 1);
		}
		/** Табло на стене: лимиты Claude и время. */
		board(g) {
			if (this.L.wall < 44) return;
			const L = this.L, x = L.W - 110, y = L.big ? 12 : 7, info = this.info || {};
			px(g, "rgba(20,14,26,.3)", x + 1, y + 24, 48, 2); px(g, "#1a1d28", x, y, 48, 24); px(g, "#3a3f52", x, y, 48, 1); px(g, "#0b0d13", x + 2, y + 2, 44, 20);
			const big = { 0: [7, 5, 5, 5, 7], 1: [2, 6, 2, 2, 7], 2: [7, 1, 7, 4, 7], 3: [7, 1, 7, 1, 7], 4: [5, 5, 7, 1, 1], 5: [7, 4, 7, 1, 7], 6: [7, 4, 7, 5, 7], 7: [7, 1, 1, 1, 1], 8: [7, 5, 7, 5, 7], 9: [7, 5, 7, 1, 7] };
			const put = (s, X, Y, c, k) => { for (const ch of s) { if (ch === ":") { px(g, c, X, Y + k, k, k); px(g, c, X, Y + 3 * k, k, k); X += 2 * k; continue; } big[ch].forEach((row, r) => { for (let b = 0; b < 3; b++) if (row >> (2 - b) & 1) px(g, c, X + b * k, Y + r * k, k, k); }); X += 4 * k; } };
			const d = new Date();
			put(String(d.getHours()).padStart(2, "0") + ":" + String(d.getMinutes()).padStart(2, "0"), x + 7, y + 4, "#ffd98c", 2);
			const bar = (v, X) => { px(g, "#2a2e3c", X, y + 17, 18, 3); if (v !== undefined) px(g, v > 85 ? "#ff6a5c" : v > 60 ? "#ffc24b" : "#5fd39a", X, y + 17, Math.max(1, Math.round(18 * Math.min(100, v) / 100)), 3); };
			bar(info.five, x + 4); bar(info.week, x + 26);
		}
	}

	/* ---------- один человек отдельно: свёрнутый остров, списки, карточки ---------- */
	const singles = new Set(); let beat = 0, timer = 0;
	function paintOne(c) {
		const g = c.getContext("2d"), p = look(c.who), n = beat + p.beat, pose = c.dataset.pose; g.clearRect(0, 0, c.width, c.height);
		const typing = pose === "working", shut = pose === "idle" || n % 43 < 2, cx = 13;
		drawTop(g, p, cx, 17, 21);
		if (pose === "waiting") { const w = (n >> 2) % 2; limb(g, p.wear[0], 23, 22, 24 + w, 13, 4); raw(g, p.skin[1], 22 + w, 4, 6, 8); raw(g, p.skin[0], 23 + w, 5, 4, 6); }
		drawHead2(g, p, 3, typing && n % 26 < 2 ? 1 : 0, { shut, down: typing, mouth: pose === "waiting" ? "open" : pose === "error" ? "frown" : "smile", mood: pose === "waiting" ? "up" : pose === "error" ? "sad" : undefined, eyes: pose === "error" ? "x" : undefined });
		if (typing) { raw(g, "#c9cedb", 5, 29, 16, 7); raw(g, "#eef0f6", 5, 29, 16, 1); raw(g, "#ff9d6b", 11, 32, 3, 2); }
		if (pose === "done") { mug(g, 9, 24, 8, 8); hand(g, p, 5, 27, 5, 4); hand(g, p, 17, 27, 5, 4); }
		if (pose === "error") for (let i = 0; i < 4; i++) raw(g, "#ff6a5c", 22 + i, 2 + i, 1, 1);
	}
	function person(id, pose, size) {
		const c = canvasOf(27, 36), dpr = root.devicePixelRatio || 1, k = Math.max(1, Math.round(size * dpr / 36));
		c.className = "person"; c.who = id; c.dataset.pose = pose; c.style.width = 27 * k / dpr + "px"; c.style.height = 36 * k / dpr + "px"; paintOne(c); singles.add(c); wake(); return c;
	}
	let still = () => false;
	function wake(isStill) {
		if (isStill) still = isStill;
		if (timer) return;
		timer = setInterval(() => {
			let moving = 0;
			for (const c of singles) { if (!c.isConnected) { if ((c.age = (c.age || 0) + 1) > 20) singles.delete(c); continue; } if (still() || c.dataset.pose === "idle" || c.dataset.pose === "done" || !c.offsetWidth) continue; moving++; paintOne(c); }
			beat++;
			if (!moving && beat % 20 === 0) { clearInterval(timer); timer = 0; }
		}, 130);
	}
	/** Сцена с подписями: одна и та же в острове и в большом окне. `who` — чат по номеру. */
	function mount(host, tags, { who, name, about, pick, tip, labelMax }) {
		const scene = new Office(host);
		if (labelMax) scene.labelMax = labelMax;
		host.append(tags);
		const tipEl = document.createElement("div"); tipEl.className = "cat-tip"; tipEl.hidden = true; host.append(tipEl);
		scene.onSeats = (list) => tags.replaceChildren(...list.map((p) => {
			const a = who(p.id), tag = document.createElement("button"), text = document.createElement("span");
			tag.type = "button";
			tag.className = "tag is-" + (a ? a.state : "idle") + (p.sofa ? " on-hover" : "");
			text.className = "ellipsis";
			text.textContent = a ? name(a) : "";
			tag.append(text);
			tag.style.left = p.x + "px";
			tag.style.top = p.y + "px";
			tag.dataset.id = p.id;
			tag.title = a ? about(a) : "";
			tag.addEventListener("click", (e) => { e.stopPropagation(); if (who(p.id)) pick(who(p.id)); });
			return tag;
		}));
		const point = (id) => {
			if (scene.hover === id) return;
			scene.hover = id;
			tags.querySelectorAll(".tag").forEach((x) => x.classList.toggle("on", x.dataset.id === id));
			host.style.cursor = (scene.hover || scene.catHover) ? "pointer" : "";
		};
		const placeTip = () => {
			const pt = scene.catPoint(); if (!pt) return;
			const w = tipEl.offsetWidth || 130, h = tipEl.offsetHeight || 22, hw = host.clientWidth;
			tipEl.style.left = Math.max(w / 2 + 4, Math.min(hw - w / 2 - 4, pt.x)) + "px";
			tipEl.style.top = Math.max(h + 2, pt.y - 16) + "px";
		};
		const setCat = (id) => {
			if (id) {
				const a = who(id);
				tipEl.textContent = a && tip ? tip(a, scene.catWaited()) : "";
				tipEl.hidden = !tipEl.textContent;
				if (!tipEl.hidden) placeTip();
			} else { tipEl.hidden = true; tipEl.textContent = ""; }
			scene.catHover = id;
			host.style.cursor = (scene.hover || scene.catHover) ? "pointer" : "";
		};
		const where = (e) => { const r = host.getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top]; };
		host.addEventListener("pointermove", (e) => {
			const tag = e.target.closest(".tag"), [x, y] = where(e);
			point(tag ? tag.dataset.id : (scene.hit(x, y) || null));
			setCat(tag ? null : scene.hitCat(x, y));
		});
		host.addEventListener("pointerleave", () => { point(null); setCat(null); });
		host.addEventListener("click", (e) => {
			const [x, y] = where(e), a = who(scene.hit(x, y));
			if (a) { e.stopPropagation(); pick(a); return; }
			const b = who(scene.hitCat(x, y));
			if (b) { e.stopPropagation(); pick(b); }
		});
		return scene;
	}
	root.MaestroOffice = { Office, person, wake, look, setLooks, mount, catPick };
	root.MaestroPeople = { person, wake, setLooks };
})(typeof window !== "undefined" ? window : globalThis);
