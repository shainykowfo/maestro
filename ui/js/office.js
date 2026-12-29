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
	const looks = new Map();
	function look(id) {
		id = String(id || "claude");
		if (!looks.has(id)) {
			const h = hash(id), wear = WEAR[(h >>> 9) % WEAR.length];
			looks.set(id, { skin: SKIN[h % SKIN.length], hair: HAIR[(h >>> 4) % HAIR.length], wear, head: HEADS[(h >>> 14) % HEADS.length], glasses: (h >>> 18) % 4 === 0, beat: (h >>> 21) % 24, pants: ["#39405a", "#4b4038", "#2f3340"][(h >>> 25) % 3] });
		}
		return looks.get(id);
	}
	const px = (g, c, x, y, w = 1, h = 1) => { g.fillStyle = c; g.fillRect(x, y, w, h); };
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
		px(g, "rgba(40,20,10,.3)", x - 11, y + 10, 23, 1);
		px(g, "#9aa0af", x - 11, y + 8, 22, 2); px(g, "#737988", x - 11, y + 9, 22, 1);
		px(g, "#c9cedb", x - 9, y - 3, 18, 11); px(g, "#eef0f6", x - 9, y - 3, 18, 1); px(g, "#dde1ea", x - 9, y - 2, 1, 10); px(g, "#a7adbc", x + 8, y - 2, 1, 10); px(g, "#b4bac8", x - 9, y + 7, 18, 1);
		px(g, glow, x - 1, y + 1, 3, 3); px(g, "rgba(255,255,255,.6)", x - 1, y + 1, 1, 1);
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
		const big = H > 170, rows = big ? Math.max(2, Math.min(3, 1 + Math.floor((H - 142) / 54))) : 2, more = big ? Math.max(0, Math.min(30, Math.round(((H - 142) / (rows - 1) - 56) * .55))) : 0;
		const wall = big ? 76 + more : H - 62, side = big ? 128 : 104, left = big ? 20 : 12, zone = W - side - left;
		const cols = Math.max(2, Math.floor(zone / (big ? 72 : 82))), pitch = zone / cols, seats = [], sofa = W - 60;
		for (let r = 0; r < rows; r++) {
			const y = big ? wall + 46 + Math.round(r * (H - wall - 66) / Math.max(1, rows - 1)) : r ? H - 4 : H - 31, odd = r % 2;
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
		const c = canvasOf(L.W, L.H), g = c.getContext("2d"), { W, H, wall } = L, day = phase(hour);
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
		const c = canvasOf(L.W, L.H), g = c.getContext("2d");
		px(g, night ? "#8f91bf" : dusk ? "#ccb0b6" : "#f2eff4", 0, 0, L.W, L.H);
		g.globalCompositeOperation = "lighter";
		const glow = (x, y, r, col, k) => { const a = g.createRadialGradient(x, y, 0, x, y, r); a.addColorStop(0, col); a.addColorStop(1, "rgba(0,0,0,0)"); g.globalAlpha = k; g.fillStyle = a; g.fillRect(0, 0, L.W, L.H); g.globalAlpha = 1; };
		if (night || dusk) { const k = night ? .95 : .4; glow(L.W - 11, L.wall - 20, 104, "#dc9a4e", k); for (const s of L.seats) if (s.seed % 4 === 2) glow(s.x - 17, s.y - 20, 46, "#c98a44", k * .7); for (let x = 60; x < L.W - 100; x += 120) glow(x, -6, 118, "#94724e", k * .7); if (L.bar) glow(L.bar.x + 44, L.bar.y - 20, 80, "#c98d4d", k * .8); }
		// окно и табло светятся сами
		g.globalCompositeOperation = "source-over"; if (now !== "day") { px(g, night ? "#d6d6ea" : "#f3e6e2", ...L.win); px(g, "#fff", L.W - 110, L.big ? 12 : 7, 48, 24); }
		// края чуть темнее середины
		g.globalCompositeOperation = "multiply"; const v = g.createRadialGradient(L.W / 2, L.H * .55, L.H * .5, L.W / 2, L.H * .55, L.W * .62); v.addColorStop(0, "#fff"); v.addColorStop(1, "#c9c2d2"); g.fillStyle = v; g.fillRect(0, 0, L.W, L.H);
		return c;
	}

	/* ---------- живая сцена ---------- */
	const TICK = 100;
	class Office {
		constructor(host) {
			this.host = host; this.canvas = canvasOf(1, 1); this.canvas.className = "office-canvas"; host.append(this.canvas);
			this.actors = new Map(); this.tick = 0; this.hover = null; this.hour = null; this.timer = 0;
		}
		resize() {
			const dpr = root.devicePixelRatio || 1, w = this.host.clientWidth, h = this.host.clientHeight, k = Math.max(1, Math.round((h > 260 ? Math.max(1.7, Math.min(w / 340, h / 190)) : 1.7) * dpr));
			if (!w || !h) return false;
			const W = Math.ceil(w * dpr / k), H = Math.ceil(h * dpr / k), hour = this.hour === null ? new Date().getHours() + new Date().getMinutes() / 60 : this.hour, key = [W, H, Math.floor(hour * 2)].join();
			if (key !== this.key) {
				this.key = key; this.unit = k / dpr; this.canvas.width = W; this.canvas.height = H;
				this.canvas.style.width = W * this.unit + "px"; this.canvas.style.height = H * this.unit + "px";
				this.L = layout(W, H); this.bg = room(this.L, hour); this.light = lightOf(this.L, hour);
				this.front = canvasOf(W, H);
				for (const a of this.actors.values()) a.place = null;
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
			for (const a of this.actors.values()) if (a.place && !a.goal && !a.gone) list.push({ id: a.id, sofa: !!(a.place.sofa || a.place.stand), x: Math.round(a.place.x * u), y: Math.round((a.place.sofa ? this.L.wall + 26 : a.place.stand ? a.place.y + 5 : a.place.y - 6) * u) });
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
		draw() {
			const g = this.canvas.getContext("2d"), L = this.L, t = this.tick, music = this.info && this.info.music;
			g.drawImage(this.bg, 0, 0);
			this.board(g);
			const things = [{ y: L.big ? L.wall + 56 : L.H - 2, draw: () => table(g, L) }, { y: L.cat.y, draw: () => cat(g, L.cat.x, L.cat.y, t) }], glows = [], marks = [], busy = new Map();
			for (const a of this.actors.values()) {
				if (!a.place) continue;
				const p = look(a.id), n = t + p.beat;
				if (a.goal) {
					const gone = ++a.walk * 4.2;
					a.at = this.along(a.path, gone);
					if (gone >= a.path.total) { a.place = a.goal; a.goal = null; if (a.gone) { this.actors.delete(a.id); continue; } this.tell(); }
					const { x, y } = a.at, st = 1 + (a.walk >> 1) % 2;
					things.push({ y: y + .5, draw: () => standing(g, p, Math.round(x) - 7, Math.round(y), { step: st, phones: music }) });
					continue;
				}
				a.at = { x: a.place.x, y: a.place.y };
				if (a.place.stand) {
					const { x, y } = a.place, sip = n % 60 > 48;
					things.push({ y, draw: () => { standing(g, p, x - 7, y, { shut: sip || n % 43 < 2, phones: music }); const my = y - (sip ? 23 : 15); px(g, p.skin[0], x + 4, my + 1, 2, 2); px(g, "#f4f0e8", x + 1, my, 4, 4); px(g, "#cbc4b7", x + 4, my, 1, 4); } });
					marks.push([a, x, y - 36]); continue;
				}
				if (a.place.sofa) {
					const x = a.place.x, y = L.wall - 1, sip = n % 60 > 50;
					things.push({ y: L.wall + 8, draw: () => {
						px(g, p.pants, x - 6, y + 11, 5, 9); px(g, p.pants, x + 1, y + 11, 5, 9); px(g, "#1d1a20", x - 7, y + 19, 5, 2); px(g, "#1d1a20", x + 1, y + 19, 5, 2);
						drawTorso(g, p, x - 7, y, 12, 0, 0); drawHead(g, p, x - 7, y - 13, { shut: sip || n % 37 === 0, phones: music });
						const my = sip ? y - 2 : y + 6; px(g, p.skin[0], x + 1, my + 1, 2, 2); px(g, p.skin[0], x - 4, my + 1, 2, 2); px(g, "#f1ede4", x - 2, my, 4, 4); px(g, "#c9c3b6", x + 1, my, 1, 4);
						if (!sip) for (let i = 0; i < 3; i++) px(g, `rgba(255,255,255,${.35 - i * .1})`, x - 1 + ((n >> 2) + i) % 2, my - 3 - i * 2);
					} });
					marks.push([a, x, y - 15]); continue;
				}
				busy.set(a.place, a);
			}
			if (L.bar) things.push({ y: L.bar.y + 14, draw: () => kitchen(g, L, t, [...this.actors.values()].some((a) => a.place && a.place.stand)) });
			for (const s of L.seats) {
				const a = busy.get(s), top = s.y - 17;
				things.push({ y: s.y, draw: () => {
					if (a) this.person(g, a, s, t, music);
					desk(g, s.x, s.y, s.seed);
					const pose = a ? a.pose : "", col = pose === "waiting" ? "#ffc24b" : pose === "error" ? "#ff6a5c" : pose === "working" ? "#ff9d6b" : "#7c8296";
					laptop(g, s.x, top - 5, col);
					if (a && a.pose === "waiting") this.arm(g, look(a.id), s, t);
					for (let i = 0; a && i < Math.min(2, a.helpers || 0); i++) this.robot(g, s.x + (i ? -17 : 14), top - 3, t + i * 5);
				} });
				if (a) { if (a.pose === "working" || a.pose === "waiting") glows.push([s.x, top - 14, a.pose === "waiting" ? "#a8761e" : "#3d5f96"]); marks.push([a, s.x, top - (a.pose === "waiting" ? 34 : 27)]); }
			}
			things.sort((a, b) => a.y - b.y).forEach((o) => o.draw());
			g.globalCompositeOperation = "multiply"; g.drawImage(this.light, 0, 0);
			g.globalCompositeOperation = "lighter";
			for (const [x, y, c] of glows) { const r = g.createRadialGradient(x, y, 0, x, y, 17); r.addColorStop(0, c); r.addColorStop(1, "rgba(0,0,0,0)"); g.globalAlpha = .34; g.fillStyle = r; g.fillRect(x - 17, y - 17, 34, 34); }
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
		const typing = pose === "working", up = pose === "waiting" ? 0 : 1, shut = pose === "idle" || n % 43 < 2;
		drawTorso(g, p, 2, 14 + up, 8, typing && n % 4 < 2 ? 1 : 0, typing && n % 4 >= 2 ? 1 : 0);
		drawHead(g, p, 2, 1 + up + (typing && n % 26 < 2 ? 1 : 0), { shut, mouth: pose === "waiting" && n % 10 < 5 });
		if (typing) { px(g, "#c4c9d6", 3, 17, 12, 6); px(g, "#eef0f6", 3, 17, 12, 1); px(g, "#ff9d6b", 8, 19, 2, 2); }
		if (pose === "waiting") { const w = (n >> 2) % 2; px(g, p.wear[0], 14, 12, 3, 6); px(g, p.skin[0], 14 + w, 8, 3, 4); }
		if (pose === "done") { px(g, "#f1ede4", 7, 18, 4, 4); px(g, p.skin[0], 5, 19, 2, 2); px(g, p.skin[0], 11, 19, 2, 2); }
	}
	function person(id, pose, size) {
		const c = canvasOf(18, 22), dpr = root.devicePixelRatio || 1, k = Math.max(1, Math.round(size * dpr / 22));
		c.className = "person"; c.who = id; c.dataset.pose = pose; c.style.width = 18 * k / dpr + "px"; c.style.height = 22 * k / dpr + "px"; paintOne(c); singles.add(c); wake(); return c;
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
	function mount(host, tags, { who, name, about, pick }) {
		const scene = new Office(host);
		host.append(tags);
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
			host.style.cursor = id ? "pointer" : "";
		};
		const at = (e) => { const r = host.getBoundingClientRect(); return scene.hit(e.clientX - r.left, e.clientY - r.top); };
		host.addEventListener("pointermove", (e) => { const tag = e.target.closest(".tag"); point(tag ? tag.dataset.id : at(e)); });
		host.addEventListener("pointerleave", () => point(null));
		host.addEventListener("click", (e) => { const a = who(at(e)); if (a) { e.stopPropagation(); pick(a); } });
		return scene;
	}
	root.MaestroOffice = { Office, person, wake, look, mount };
	root.MaestroPeople = { person, wake };
})(typeof window !== "undefined" ? window : globalThis);
