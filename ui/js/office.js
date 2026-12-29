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
	function plant(g, x, y, big) {
		const a = "#3f8a5b", b = "#2b6846", c = "#64b37d";
		const n = big ? 9 : 5;
		for (let i = 0; i < n; i++) {
			const k = (i - (n - 1) / 2) / n * 2, len = (big ? 17 : 8) * (1 - Math.abs(k) * .35);
			for (let s = 0; s < len; s++) { const bend = k * s * (.35 + s / len * .55); px(g, s > len * .6 ? c : i % 2 ? a : b, Math.round(x + bend), Math.round(y - s), s > len * .35 && s < len * .9 ? 2 : 1); }
		}
		const w = big ? 10 : 6, h = big ? 8 : 4;
		px(g, "#c9b9a4", x - w / 2, y, w, h); px(g, "#e4d7c4", x - w / 2, y, w, 1); px(g, "#a08e79", x + w / 2 - 2, y + 1, 2, h - 1);
	}
	function books(g, x, y, w, seed) {
		const cols = ["#b5553c", "#d8a546", "#4f7f8f", "#6a5a8c", "#d9d2c3", "#4b8062", "#8c4458"];
		for (let i = 0, at = 0; at < w - 1; i++) { const bw = 1 + Math.floor(rnd(seed + i) * 2.4), h = 6 + Math.floor(rnd(seed + i * 3) * 3); if (rnd(seed + i * 7) > .12) { px(g, cols[Math.floor(rnd(seed + i * 5) * 7)], x + at, y - h, Math.min(bw, w - at), h); px(g, "rgba(255,255,255,.22)", x + at, y - h, 1, 1); } at += bw; }
	}
	function desk(g, x, y, seed) {
		// x — центр, y — пол под передним краем
		const w = 50, l = x - 25, top = y - 17;
		px(g, "rgba(0,0,0,.22)", l + 1, y - 2, w + 2, 4);
		px(g, "#5c3d2a", l + 2, top + 12, 3, 6); px(g, "#5c3d2a", l + w - 5, top + 12, 3, 6);
		px(g, "#c08a58", l, top, w, 6); px(g, "#d9a672", l, top, w, 1); px(g, "#ad7947", l + 4, top + 3, 20, 1); px(g, "#ad7947", l + 30, top + 4, 14, 1);
		px(g, "#8f5f3b", l, top + 6, w, 7); px(g, "#a87148", l, top + 6, w, 1); px(g, "#744a2d", l, top + 12, w, 1);
		if (seed % 3 === 0) { plant(g, l + 6, top - 2, false); } else if (seed % 3 === 1) { px(g, "#ece6da", l + 3, top + 1, 9, 3); px(g, "#c5bdae", l + 3, top + 3, 9, 1); px(g, "#d9694a", l + 4, top - 1, 7, 2); }
		else { px(g, "#23262f", l + 5, top + 2, 6, 1); px(g, "#3a3f4d", l + 7, top - 9, 1, 11); px(g, "#f2b33d", l + 6, top - 12, 7, 3); px(g, "#ffe2a0", l + 7, top - 9, 5, 1); }
		px(g, "#f1ede4", x + 17, top - 1, 4, 4); px(g, "#c9c3b6", x + 20, top, 2, 2); px(g, "#6b4630", x + 17, top - 1, 4, 1);
	}
	function laptop(g, x, y, glow) {
		px(g, "#8e94a3", x - 10, y + 8, 20, 2); px(g, "#6d7382", x - 10, y + 9, 20, 1);
		px(g, "#c4c9d6", x - 9, y - 3, 18, 11); px(g, "#e6e9f1", x - 9, y - 3, 18, 1); px(g, "#a4aaba", x + 8, y - 2, 1, 10);
		px(g, glow, x - 1, y + 1, 3, 3); px(g, "rgba(255,255,255,.5)", x - 1, y + 1, 1, 1);
	}

	/* ---------- комната ---------- */
	function sky(g, x, y, w, h, hour) {
		const night = hour < 6.5 || hour >= 19, dusk = !night && (hour < 8 || hour >= 16.5);
		const stops = night ? ["#0d1330", "#1b2450", "#3a3a72"] : dusk ? ["#3c4a86", "#c56f7a", "#f7b26a"] : ["#6fa8dc", "#a5cdec", "#dcecf2"];
		const n = Math.ceil(h / 3);
		for (let i = 0; i < n; i++) { const k = i / (n - 1) * 2, j = Math.min(1, Math.floor(k)); px(g, mix(stops[j], stops[j + 1], k - j), x, y + i * 3, w, 3); }
		if (night) for (let i = 0; i < w / 7; i++) px(g, `rgba(255,255,255,${.25 + rnd(i) * .6})`, x + Math.floor(rnd(i + 50) * w), y + Math.floor(rnd(i + 90) * h * .5));
		if (night) { const mx = x + Math.floor(w * .74), my = y + 5; px(g, "#f3ecd2", mx + 1, my, 5, 7); px(g, "#f3ecd2", mx, my + 1, 7, 5); px(g, "#d8cfae", mx + 2, my + 2, 2, 2); }
		if (!night && !dusk) for (const [cx, cy, cw] of [[.12, 6, 22], [.5, 3, 16], [.8, 9, 26]]) { px(g, "rgba(255,255,255,.75)", x + Math.floor(cx * w), y + cy, cw, 3); px(g, "rgba(255,255,255,.75)", x + Math.floor(cx * w) + 4, y + cy - 2, cw - 10, 2); }
		for (const [row, col, lit, min, max] of night ? [[1, "#232c58", "#e9b765", 9, 20], [2, "#151b3c", "#ffd98c", 5, 15]] : dusk ? [[1, "#8c5f7e", "#ffd9a0", 9, 20], [2, "#553f66", "#ffe0a8", 5, 15]] : [[1, "#9fb8cd", "#c9dbe8", 9, 20], [2, "#7892ac", "#b7ccdc", 5, 15]]) {
			for (let bx = 0, i = 0; bx < w; i++) {
				const bw = 7 + Math.floor(rnd(i * row + row * 31) * 10), bh = min + Math.floor(rnd(i * 3 + row * 17) * (max - min));
				px(g, col, x + bx, y + h - bh, Math.min(bw, w - bx), bh);
				for (let wy = 2; wy < bh - 1; wy += 3) for (let wx = 1; wx < bw - 1; wx += 2) if (bx + wx < w && rnd(i * 91 + wy * 7 + wx * 13 + row) > (night ? .55 : dusk ? .6 : .5)) px(g, lit, x + bx + wx, y + h - bh + wy);
				bx += bw + (rnd(i + row * 9) > .7 ? 2 : 0);
			}
		}
	}
	function mix(a, b, k) {
		const f = (s, i) => parseInt(s.slice(1 + i * 2, 3 + i * 2), 16);
		return "rgb(" + [0, 1, 2].map((i) => Math.round(f(a, i) + (f(b, i) - f(a, i)) * k)).join(",") + ")";
	}
	function layout(W, H) {
		const lounge = 104, left = 12, zone = W - lounge - left, back = Math.max(2, Math.floor(zone / 82)), pitch = zone / back;
		const seats = [];
		for (let i = 0; i < back; i++) seats.push({ x: Math.round(left + pitch * (i + .5) - (pitch > 84 ? 8 : 4)), y: H - 31, seed: i * 5 + 1 });
		for (let i = 0; i < back - 1; i++) seats.push({ x: Math.round(left + pitch * (i + 1) - (pitch > 84 ? 8 : 4)), y: H - 4, seed: i * 4 + 6 });
		const sofa = W - 60, sofas = [-22, 0, 22].map((d) => ({ x: sofa + d, y: H - 30, sofa: true }));
		return { W, H, wall: H - 62, seats, sofas, sofa };
	}
	function room(L, hour) {
		const c = canvasOf(L.W, L.H), g = c.getContext("2d"), { W, H, wall } = L;
		// стена
		for (let y = 0; y < wall; y++) px(g, mix("#4a4f66", "#5a5f78", y / wall), 0, y, W, 1);
		for (let x = 0; x < W; x += 26) px(g, "rgba(0,0,0,.07)", x, 0, 1, wall);
		// окно во всю стену над столами
		const wx = 10, ww = W - 128, wy = 5, wh = wall - 14, n = Math.max(3, Math.round(ww / 62));
		px(g, "#262938", wx - 2, wy - 2, ww + 4, wh + 4);
		sky(g, wx, wy, ww, wh, hour);
		for (let i = 1; i < n; i++) px(g, "#262938", wx + Math.round(ww * i / n) - 1, wy, 2, wh);
		px(g, "#262938", wx, wy + 11, ww, 1);
		for (let i = 0; i < n; i++) { const sx = wx + Math.round(ww * i / n); for (let k = 0; k < 12; k++) px(g, "rgba(255,255,255,.07)", sx + 10 + k + Math.floor(k / 2), wy + wh - 1 - k * 2, 5, 2); }
		px(g, "#7b8098", wx - 3, wy + wh + 2, ww + 6, 2); px(g, "#3d4156", wx - 3, wy + wh + 4, ww + 6, 1);
		plant(g, wx + 8, wy + wh - 2, false); books(g, wx + ww - 30, wy + wh + 2, 18, 5);
		// полка и картина справа
		px(g, "#8a5c3b", W - 50, 19, 42, 2); px(g, "#5d3c27", W - 50, 21, 42, 1); books(g, W - 48, 19, 24, 11); plant(g, W - 15, 15, false);
		px(g, "#2a2c3a", W - 76, 7, 18, 0);
		// плинтус и пол
		px(g, "#30344a", 0, wall - 3, W, 3); px(g, "#6d728c", 0, wall - 3, W, 1);
		for (let y = wall, k = 0; y < H; k++) {
			const h = 5 + Math.floor(k * .8);
			for (let x = -Math.floor(rnd(k) * 40), i = 0; x < W; i++) { const len = 34 + Math.floor(rnd(k * 13 + i) * 34), s = rnd(k * 29 + i * 3); px(g, mix("#8c6447", "#a57a58", s), x, y, len, h); px(g, "rgba(40,20,10,.28)", x + len - 1, y, 1, h); if (s > .5) px(g, "rgba(60,30,15,.16)", x + 6, y + Math.floor(h / 2), Math.floor(len * .5), 1); x += len; }
			px(g, "rgba(40,20,10,.32)", 0, y, W, 1);
			y += h;
		}
		for (let i = 0; i < 6; i++) px(g, `rgba(20,14,24,${.3 - i * .05})`, 0, wall + i, W, 1);
		// ковёр
		const rx = L.sofa - 46, rw = 92, ry = H - 28, rh = 22;
		px(g, "#a8503d", rx, ry, rw, rh); px(g, "#e4c79c", rx + 2, ry + 2, rw - 4, rh - 4); px(g, "#b95c46", rx + 3, ry + 3, rw - 6, rh - 6);
		for (let i = 0; i < rw - 12; i += 8) { px(g, "#e4c79c", rx + 7 + i, ry + 6, 3, 1); px(g, "#e4c79c", rx + 8 + i, ry + 5, 1, 3); px(g, "#d98d5f", rx + 7 + i, ry + rh - 7, 3, 1); }
		// диван у стены
		const sx = L.sofa - 37, sy = wall - 9;
		px(g, "rgba(0,0,0,.25)", sx + 1, sy + 30, 74, 3);
		px(g, "#3d6b68", sx, sy, 74, 17); px(g, "#528883", sx, sy, 74, 2); px(g, "#33595a", sx + 24, sy + 3, 1, 13); px(g, "#33595a", sx + 49, sy + 3, 1, 13);
		px(g, "#4b7e7a", sx + 2, sy + 16, 70, 8); px(g, "#629a94", sx + 2, sy + 16, 70, 1); px(g, "#33595a", sx + 25, sy + 17, 1, 6); px(g, "#33595a", sx + 48, sy + 17, 1, 6);
		px(g, "#2f5352", sx, sy + 24, 74, 5); px(g, "#3d6b68", sx - 5, sy + 8, 8, 21); px(g, "#528883", sx - 5, sy + 8, 8, 2); px(g, "#3d6b68", sx + 71, sy + 8, 8, 21); px(g, "#528883", sx + 71, sy + 8, 8, 2);
		px(g, "#2a1c18", sx - 3, sy + 29, 3, 2); px(g, "#2a1c18", sx + 74, sy + 29, 3, 2);
		px(g, "#e0a63f", sx + 4, sy + 7, 9, 9); px(g, "#f3c568", sx + 4, sy + 7, 9, 1);
		// торшер
		px(g, "#23262f", W - 11, wall - 22, 1, 46); px(g, "#23262f", W - 14, wall + 24, 7, 2); px(g, "#ffd98c", W - 16, wall - 30, 11, 8); px(g, "#fff0c4", W - 14, wall - 29, 6, 6); px(g, "#d9a24a", W - 16, wall - 23, 11, 1);
		plant(g, W - 112, wall + 6, true);
		for (const s of L.seats) { const cy = s.y - 34; px(g, "rgba(0,0,0,.2)", s.x - 8, s.y - 6, 16, 3); px(g, "#23252f", s.x - 8, cy + 6, 16, 15); px(g, "#353845", s.x - 7, cy + 5, 14, 2); }
		return c;
	}
	function table(g, L) {
		const x = L.sofa, y = L.H - 10;
		px(g, "rgba(0,0,0,.25)", x - 19, y + 6, 38, 3); px(g, "#5c3d2a", x - 17, y, 3, 8); px(g, "#5c3d2a", x + 14, y, 3, 8);
		px(g, "#c79463", x - 20, y - 3, 40, 4); px(g, "#e0b383", x - 20, y - 3, 40, 1); px(g, "#8f5f3b", x - 20, y + 1, 40, 2);
		px(g, "#ece6da", x - 13, y - 4, 10, 2); px(g, "#4f7f8f", x - 12, y - 5, 9, 1); px(g, "#f1ede4", x + 6, y - 6, 4, 4); px(g, "#6b4630", x + 6, y - 6, 4, 1);
	}
	function lightOf(L, hour) {
		const night = hour < 6.5 || hour >= 19, dusk = !night && (hour < 8 || hour >= 16.5);
		const c = canvasOf(L.W, L.H), g = c.getContext("2d");
		px(g, night ? "#6a6c9c" : dusk ? "#c2a5ac" : "#eeeaf0", 0, 0, L.W, L.H);
		g.globalCompositeOperation = "lighter";
		const glow = (x, y, r, col, k) => { const a = g.createRadialGradient(x, y, 0, x, y, r); a.addColorStop(0, col); a.addColorStop(1, "rgba(0,0,0,0)"); g.globalAlpha = k; g.fillStyle = a; g.fillRect(0, 0, L.W, L.H); g.globalAlpha = 1; };
		if (night || dusk) { const k = night ? .9 : .4; glow(L.W - 11, L.wall - 24, 96, "#d99548", k); for (const s of L.seats) if (s.seed % 3 === 2) glow(s.x - 16, s.y - 20, 44, "#d99548", k * .8); for (let x = 60; x < L.W - 110; x += 120) glow(x, -6, 110, "#8a6a48", k * .7); }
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
			const dpr = root.devicePixelRatio || 1, k = Math.max(1, Math.round(1.7 * dpr)), w = this.host.clientWidth, h = this.host.clientHeight;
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
			for (const x of list) { seen.add(x.id); const a = this.actors.get(x.id); if (a) Object.assign(a, x); else this.actors.set(x.id, { ...x, desk: -1, place: null }); }
			for (const id of [...this.actors.keys()]) if (!seen.has(id)) this.actors.delete(id);
			this.seat();
		}
		seat() {
			if (!this.L) return;
			const { seats, sofas } = this.L, order = seats.map((_, i) => i).sort((a, b) => (Math.abs(seats[a].x - this.L.W * .36) + (seats[a].y < this.L.H - 20 ? 0 : 60)) - (Math.abs(seats[b].x - this.L.W * .36) + (seats[b].y < this.L.H - 20 ? 0 : 60)));
			const taken = new Set([...this.actors.values()].map((a) => a.desk).filter((d) => d >= 0 && d < seats.length));
			let rest = 0;
			for (const a of this.actors.values()) {
				if (a.desk < 0 || a.desk >= seats.length) { const free = order.find((i) => !taken.has(i)); a.desk = free === undefined ? -1 : free; taken.add(a.desk); }
				const goal = a.pose === "done" && rest < sofas.length ? sofas[rest++] : a.desk >= 0 ? seats[a.desk] : null;
				if (!a.place) a.place = goal; else if (goal && a.place !== goal && a.goal !== goal) { a.from = a.at || { x: a.place.x, y: a.place.y }; a.walk = 0; a.goal = goal; }
			}
		}
		/** Подписи под людьми: места в CSS-пикселях. */
		tell() {
			if (!this.onSeats || !this.L) return;
			const u = this.unit, list = [];
			for (const a of this.actors.values()) if (a.place && !a.goal) list.push({ id: a.id, sofa: !!a.place.sofa, x: Math.round(a.place.x * u), y: Math.round((a.place.sofa ? this.L.wall + 24 : a.place.y - 7) * u) });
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
			const things = [{ y: L.H - 2, draw: () => table(g, L) }], glows = [], marks = [], busy = new Map();
			for (const a of this.actors.values()) {
				if (!a.place) continue;
				const p = look(a.id), n = t + p.beat;
				if (a.goal) {
					const steps = Math.max(8, Math.hypot(a.goal.x - a.from.x, a.goal.y - a.from.y) / 5), k = Math.min(1, ++a.walk / steps);
					a.at = { x: a.from.x + (a.goal.x - a.from.x) * k, y: a.from.y + (a.goal.y - a.from.y) * k };
					if (k >= 1) { a.place = a.goal; a.goal = null; this.tell(); }
					const { x, y } = a.at, st = 1 + (a.walk >> 1) % 2;
					things.push({ y: y + .5, draw: () => standing(g, p, Math.round(x) - 7, Math.round(y), { step: st, phones: music }) });
					continue;
				}
				a.at = { x: a.place.x, y: a.place.y };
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
			for (const [x, y, c] of glows) { const r = g.createRadialGradient(x, y, 0, x, y, 17); r.addColorStop(0, c); r.addColorStop(1, "rgba(0,0,0,0)"); g.globalAlpha = .55; g.fillStyle = r; g.fillRect(x - 17, y - 17, 34, 34); }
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
			const L = this.L, x = L.W - 110, y = 7, info = this.info || {};
			px(g, "#15171f", x, y, 48, 24); px(g, "#0b0d13", x + 2, y + 2, 44, 20);
			const D = { 0: "757557", 1: "262227", 2: "717747", 3: "717717", 4: "557711", 5: "747717", 6: "747757", 7: "711111", 8: "757757", 9: "757717" };
			const big = { 0: [7, 5, 5, 5, 7], 1: [2, 6, 2, 2, 7], 2: [7, 1, 7, 4, 7], 3: [7, 1, 7, 1, 7], 4: [5, 5, 7, 1, 1], 5: [7, 4, 7, 1, 7], 6: [7, 4, 7, 5, 7], 7: [7, 1, 1, 1, 1], 8: [7, 5, 7, 5, 7], 9: [7, 5, 7, 1, 7] };
			const put = (s, X, Y, c, k) => { for (const ch of s) { if (ch === ":") { px(g, c, X, Y + k, k, k); px(g, c, X, Y + 3 * k, k, k); X += 2 * k; continue; } big[ch].forEach((row, r) => { for (let b = 0; b < 3; b++) if (row >> (2 - b) & 1) px(g, c, X + b * k, Y + r * k, k, k); }); X += 4 * k; } };
			void D; const d = new Date();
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
	root.MaestroOffice = { Office, person, wake, look };
	root.MaestroPeople = { person, wake };
})(typeof window !== "undefined" ? window : globalThis);
