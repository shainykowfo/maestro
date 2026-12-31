// Юнит-тесты для ui/js/priority.js, ui/js/color.js и ui/js/i18n.js
// Запуск: node ui/test/priority.test.mjs
import assert from "node:assert/strict";
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const P = require("../js/priority.js");
const C = require("../js/color.js");
const I = require("../js/i18n.js");

const now = 1_790_000_000_000;
const playingMedia = { players: [{ id: "sp", playing: true, title: "Song" }], active: "sp" };
const pausedMedia = { players: [{ id: "sp", playing: false, title: "Song" }], active: "sp" };
const workingAgent = { id: "a1", project: "Voxly", state: "working" };
const errAgent = { id: "a2", project: "Voxly", state: "error", action: "Build failed" };
const runningMode = { list: [], run: { mode: "Самоулучшение", state: "running" } };
const permAsk = { id: "p1", kind: "permission", tool: "Bash", text: "npm run build" };
const qAsk = { id: "q1", kind: "question", questions: [{ question: "A or B?", options: [] }] };

let passed = 0;
function test(name, fn) { fn(); passed++; console.log("OK   " + name); }

test("пусто → idle/empty", () => {
  const r = P.resolve({ now });
  assert.equal(r.state, "idle");
  assert.equal(r.idleKind, "empty");
});

test("только работающий агент → idle/agents", () => {
  const r = P.resolve({ now, agents: [workingAgent] });
  assert.equal(r.state, "idle");
  assert.equal(r.idleKind, "agents");
  assert.equal(r.badge.workingCount, 1);
});

test("только музыка → idle/music", () => {
  const r = P.resolve({ now, media: playingMedia });
  assert.equal(r.state, "idle");
  assert.equal(r.idleKind, "music");
});

test("музыка и агент → idle/both", () => {
  const r = P.resolve({ now, media: playingMedia, agents: [workingAgent] });
  assert.equal(r.state, "idle");
  assert.equal(r.idleKind, "both");
});

test("пауза + агент → idle/agents", () => {
  const r = P.resolve({ now, media: pausedMedia, agents: [workingAgent] });
  assert.equal(r.state, "idle");
  assert.equal(r.idleKind, "agents");
});

test("hud главнее музыки, но истекает через 1.5с", () => {
  const r1 = P.resolve({ now, media: playingMedia, hud: { kind: "volume", value: 0.5 }, hudUntil: now + 1500 });
  assert.equal(r1.state, "hud");
  const r2 = P.resolve({ now: now + 1600, media: playingMedia, hud: { kind: "volume", value: 0.5 }, hudUntil: now + 1500 });
  assert.equal(r2.state, "idle");
  assert.equal(r2.idleKind, "music");
});

test("громкость видна поверх работы режима и «готово»", () => {
  const hud = { kind: "volume", value: 0.5 }, hudUntil = now + 1500;
  assert.equal(P.resolve({ now, modes: runningMode, hud, hudUntil }).state, "hud");
  assert.equal(P.resolve({ now, ready: { text: "Готово" }, readyUntil: now + 3000, hud, hudUntil }).state, "hud");
  assert.equal(P.resolve({ now, modes: runningMode, hud, hudUntil: now - 1 }).state, "work");
});

test("показатель Windows прячем, только когда остров покажет громкость сам", () => {
  const settings = { levels: "maestro" }, seen = { state: "shown" };
  assert.equal(P.showsLevels({ settings, window: seen }), true);
  assert.equal(P.showsLevels({ settings, window: seen, modes: runningMode }), true);
  assert.equal(P.showsLevels({ settings: { levels: "windows" }, window: seen }), false);
  assert.equal(P.showsLevels({ settings, window: { state: "hidden" } }), false);
  assert.equal(P.showsLevels({ settings, window: seen, asks: [{ id: "a", kind: "permission" }] }), false);
  assert.equal(P.showsLevels({ settings, window: seen, error: { text: "x" } }), false);
  const pad = (n) => String(n).padStart(2, "0"), at = (m) => { const d = new Date(Date.now() + m * 60000); return pad(d.getHours()) + ":" + pad(d.getMinutes()); };
  assert.equal(P.showsLevels({ settings: { ...settings, quietFrom: at(-5), quietTo: at(5) }, window: seen }), false);
  assert.ok(P.isLevel("brightness") && P.isLevel("mute") && !P.isLevel("charger") && !P.isLevel("mic"));
});

test("готово главнее режима", () => {
  const r = P.resolve({ now, modes: runningMode, ready: { text: "Готово" }, readyUntil: now + 3000 });
  assert.equal(r.state, "ready");
});

test("ошибка главнее готово", () => {
  const r = P.resolve({ now, error: { text: "Сбой" }, ready: { text: "Готово" }, readyUntil: now + 3000 });
  assert.equal(r.state, "error");
});

test("ошибка агента поднимается в error", () => {
  const r = P.resolve({ now, agents: [errAgent], media: playingMedia });
  assert.equal(r.state, "error");
});

test("разрешение главнее ошибки", () => {
  const r = P.resolve({ now, asks: [permAsk], error: { text: "Сбой" } });
  assert.equal(r.state, "permission");
});

test("вопрос главнее разрешения", () => {
  const r = P.resolve({ now, asks: [permAsk, qAsk] });
  assert.equal(r.state, "question");
});

test("итог режима выходит вперёд, пока не посмотрели, и остаётся галочкой", () => {
  const run = { id: "r1", state: "done", seen: false };
  const up = P.resolve({ now, modes: { run }, verdictUntil: now + 1000, media: playingMedia });
  assert.equal(up.state, "verdict");
  const later = P.resolve({ now, modes: { run }, verdictUntil: now - 1 });
  assert.equal(later.state + later.idleKind, "idleresult");
  const music = P.resolve({ now, modes: { run }, verdictUntil: 0, media: playingMedia });
  assert.equal(music.idleKind + music.badge.freshRun, "musicdone");
  const seen = P.resolve({ now, modes: { run: { ...run, seen: true } }, verdictUntil: now + 1000 });
  assert.equal(seen.state + seen.idleKind, "idleempty");
  const stopped = P.resolve({ now, modes: { run: { ...run, state: "stopped" } }, verdictUntil: now + 1000 });
  assert.equal(stopped.idleKind, "empty");
});

test("разрешение главнее итога режима", () => {
  const r = P.resolve({ now, asks: [permAsk], modes: { run: { state: "failed", seen: false } }, verdictUntil: now + 1000 });
  assert.equal(r.state, "permission");
});

test("просроченный ask игнорируется", () => {
  const expired = { ...permAsk, expiresAt: now - 10 };
  const r = P.resolve({ now, asks: [expired], media: playingMedia });
  assert.equal(r.state, "idle");
  assert.equal(r.idleKind, "music");
});

test("контраст coverPalette ≥ 4.5:1 на 12 обложках", () => {
  const white = [255, 255, 255];
  const palettes = [
    ["#060f4d", "#d719a8", "#581474"],
    ["#ffffff", "#f4f4f6", "#e6e8ec"],
    ["#050505", "#111114", "#1d1d22"],
    ["#80848c", "#a0a4ac", "#585c64"],
    ["#ff3b30", "#ffcc00", "#00c7be"],
    ["#00ff87", "#0a6b3d", "#032614"],
    ["#ff9500", "#ff5e3a", "#ffd60a"],
    ["#007aff", "#32ade6", "#05204a"],
    ["#af52de", "#5e5ce6", "#2a1654"],
    ["#ff2d55", "#ff8ab5", "#4c0a21"],
    ["#d1fae5", "#6ee7b7", "#065f46"],
    ["#f5e6d3", "#d4a373", "#6c4a2e"],
  ];
  for (const colors of palettes) {
    const pal = C.coverPalette(colors);
    for (const hex of [pal.c1, pal.c2, pal.c3]) {
      const ratio = C.contrastRatio(C.parseHex(hex), white);
      assert.ok(ratio >= 4.5, `ratio ${ratio.toFixed(2)} for ${hex}`);
    }
  }
});

test("humanPermission переводит rm -rf в человеческую фразу", () => {
  const ru = I.humanPermission("ru", { tool: "Bash", text: "rm -rf build" });
  assert.ok(ru.headline.includes("удалить build"), ru.headline);
  const en = I.humanPermission("en", { tool: "Bash", text: "rm -rf build" });
  assert.ok(en.headline.includes("delete build"), en.headline);
});

console.log(`\nALL ${passed} TESTS PASSED`);
