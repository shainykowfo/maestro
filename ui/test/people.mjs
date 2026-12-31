// Живая проверка людей и кота: сценарий кота на макетных данных, подписи на всех местах,
// подсказка и клик по коту, спокойный режим, контакт-лист обликов. Снимки — в out/people/.
//   node ui/test/people.mjs
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawn } from "node:child_process";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const uiDir = path.resolve(here, "..");
const outDir = path.resolve(here, "..", "..", "out", "people");
fs.mkdirSync(outDir, { recursive: true });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const BROWSERS = ["C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe", "C:/Program Files/Microsoft/Edge/Application/msedge.exe", "C:/Program Files/Google/Chrome/Application/chrome.exe"];
const browserPath = BROWSERS.find((p) => fs.existsSync(p));
if (!browserPath) { console.error("Browser not found"); process.exit(1); }
const port = 9600 + (process.pid % 150), profile = path.join(os.tmpdir(), "maestro-people-" + process.pid);
fs.rmSync(profile, { recursive: true, force: true });
const proc = spawn(browserPath, ["--headless=new", "--enable-gpu", "--use-angle=d3d11", "--ignore-gpu-blocklist", "--disable-background-timer-throttling", "--disable-renderer-backgrounding", `--remote-debugging-port=${port}`, `--user-data-dir=${profile}`, "--window-size=1536,864", "--force-device-scale-factor=1", "--no-first-run", "--mute-audio", "about:blank"], { stdio: "ignore", windowsHide: true });

async function endpoint() {
  for (let i = 0; i < 100; i++) {
    try { const r = await fetch(`http://127.0.0.1:${port}/json/list`); if (r.ok) { const p = (await r.json()).find((t) => t.type === "page"); if (p) return p.webSocketDebuggerUrl; } } catch {}
    await sleep(150);
  }
  throw new Error("CDP endpoint failed");
}
class CDP {
  constructor(url) { this.url = url; this.id = 0; this.pending = new Map(); this.errors = []; }
  open() {
    return new Promise((resolve, reject) => {
      this.ws = new WebSocket(this.url);
      this.ws.onopen = resolve; this.ws.onerror = () => reject(new Error("ws error"));
      this.ws.onmessage = (m) => {
        const x = JSON.parse(m.data);
        if (x.method === "Runtime.exceptionThrown") this.errors.push(x.params?.exceptionDetails?.text || "exception");
        if (x.method === "Runtime.consoleAPICalled" && x.params.type === "error") this.errors.push(x.params.args.map((a) => a.value || a.description).join(" "));
        if (x.id && this.pending.has(x.id)) { const q = this.pending.get(x.id); this.pending.delete(x.id); x.error ? q.reject(new Error(x.error.message)) : q.resolve(x.result); }
      };
    });
  }
  send(method, params = {}) { const id = ++this.id; return new Promise((resolve, reject) => { this.pending.set(id, { resolve, reject }); this.ws.send(JSON.stringify({ id, method, params })); }); }
}

const checks = [];
function check(name, ok, info = "") { checks.push(!!ok); console.log((ok ? "OK   " : "FAIL ") + name + (info ? " — " + info : "")); }

let cdp;
try {
  cdp = new CDP(await endpoint()); await cdp.open();
  const send = (m, p) => cdp.send(m, p);
  await send("Page.enable"); await send("Runtime.enable");
  const ev = async (expression) => {
    const r = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
    return r.result.value;
  };
  const waitFor = async (expr, ms = 14000) => { const t0 = Date.now(); while (Date.now() - t0 < ms) { if (await ev(expr)) return true; await sleep(120); } return false; };
  const snap = async (name) => { const { data } = await send("Page.captureScreenshot", { format: "png" }); fs.writeFileSync(path.join(outDir, name + ".png"), Buffer.from(data, "base64")); };
  const snapClip = async (name, sel) => {
    const clip = await ev(`(() => { const r = document.querySelector(${JSON.stringify(sel)}).getBoundingClientRect(); return { x: r.left, y: r.top, width: r.width, height: r.height, scale: 1 }; })()`);
    const { data } = await send("Page.captureScreenshot", { format: "png", clip });
    fs.writeFileSync(path.join(outDir, name + ".png"), Buffer.from(data, "base64"));
  };
  const snapIsland = async (name) => {
    const clip = await ev("(() => { const r = document.getElementById('island').getBoundingClientRect(); const p = 24; return { x: r.left - p, y: 0, width: r.width + p * 2, height: r.bottom + p, scale: 1 }; })()");
    const { data } = await send("Page.captureScreenshot", { format: "png", clip });
    fs.writeFileSync(path.join(outDir, name + ".png"), Buffer.from(data, "base64"));
  };

  const LONG_RU = "Очень длинное название чата про сборку релизного интерфейса";
  const LONG_EN = "Very long chat title about building the release interface";
  const NAMES = [LONG_RU, "Voxly: ускорение распознавания", "Сводка задач", "Maestro — студия", "Website", "Ревизия проекта", "Ночная сборка", "Полка и файлы"];
  const NAMES_EN = [LONG_EN, "Voxly: speech recognition speedup", "Task summary", "Maestro studio", "Website", "Project review", "Night build", "Shelf and files"];
  const mk = (n, states, names) => `((base) => Array.from({ length: ${n} }, (_, i) => { const st = ${JSON.stringify(states)}[i % ${states.length}]; const ws = st === "waiting" ? ([base - 12 * 60000, base - 5 * 60000, base - 8 * 60000, base - 2 * 60000, base - 20 * 60000, base - 3 * 60000][i % 6]) : 0; return { id: "s" + i, project: "P" + i, title: ${JSON.stringify(names)}[i % ${names.length}], state: st, action: "Ждёт разрешения: npm run build", lastMessage: "Готово", since: base - 300000, waiting_since: ws, subagents: 0 }; }))(${Date.now()})`;

  // ---------- большое окно: сценарий кота ----------
  await send("Emulation.setDeviceMetricsOverride", { width: 1164, height: 701, deviceScaleFactor: 1, mobile: false });
  await send("Page.addScriptToEvaluateOnNewDocument", { source: "localStorage.maestroSeen=1;localStorage.clear()" });
  await send("Page.navigate", { url: pathToFileURL(path.join(uiDir, "studio.html")).href });
  for (let i = 0; i < 100 && !(await ev("typeof MaestroBridge !== \'undefined\' && document.readyState === \'complete\'")); i++) await sleep(100);
  await sleep(1200);
  const setStudio = async (settings) => { await ev(`(() => { MaestroBridge.emitMock({ type: 'settings', value: Object.assign({ language: 'ru', skin: 'black', reducedMotion: 'off', music: false, agents: true, shelf: true, hud: true }, ${JSON.stringify(settings || {})}) }); return 1; })()`); await sleep(200); };
  const emitAgents = async (listExpr) => { await ev(`(() => { MaestroBridge.emitMock({ type: 'agents', list: ${listExpr} }); return 1; })()`); };
  await setStudio({});
  const BASE = await ev("Date.now()");
  const twoWaiting = `[{ id: 'a', project: 'Voxly', title: ${JSON.stringify(LONG_RU)}, state: 'waiting', action: 'Ждёт разрешения: npm run build', since: ${BASE} - 300000, waiting_since: ${BASE} - 12 * 60000, subagents: 0 }, { id: 'b', project: 'Maestro', title: 'Сводка задач', state: 'waiting', action: 'Ждёт ответа', since: ${BASE} - 200000, waiting_since: ${BASE} - 5 * 60000, subagents: 0 }]`;
  await emitAgents(twoWaiting);
  const arrivedA = await waitFor("(() => { const s = __studio.scene, c = s.catState; return !!(c && c.target === 'a' && !c.path && c.mode === 'sit' && c.goal && Math.abs(c.at.x - c.goal.x) < 0.2 && Math.abs(c.at.y - c.goal.y) < 0.2); })()");
  check("кот: двое ждут — у первого (12 мин) и сидит рядом", arrivedA, await ev("JSON.stringify({ target: __studio.scene.catState?.target, at: __studio.scene.catState?.at, goal: __studio.scene.catState?.goal, face: __studio.scene.catState?.face })"));
  await snapClip("cat-01-two-waiting", "#scene");

  // подсказка и клик по коту
  const hoverCat = async () => ev(`(() => { const sc = __studio.scene, host = document.getElementById('scene'), r = host.getBoundingClientRect(), pt = sc.catPoint(); host.dispatchEvent(new PointerEvent('pointermove', { clientX: r.left + pt.x, clientY: r.top + pt.y, bubbles: true })); const tip = document.querySelector('.cat-tip'); return { hidden: tip.hidden, text: tip.textContent, left: tip.style.left, top: tip.style.top }; })()`);
  const tipRu = await hoverCat();
  check("кот: подсказка по-русски", !tipRu.hidden && tipRu.text === "Ждёт дольше всех: 12 мин", JSON.stringify(tipRu));
  await snapClip("cat-02-tooltip-ru", "#scene");
  await setStudio({ language: "en" }); await sleep(150);
  const tipEn = await hoverCat();
  check("кот: подсказка по-английски", !tipEn.hidden && tipEn.text === "Waiting longest: 12 min", JSON.stringify(tipEn));
  await snapClip("cat-03-tooltip-en", "#scene");
  const unhoverCat = async () => ev("(() => { document.getElementById('scene').dispatchEvent(new PointerEvent('pointerleave', { bubbles: true })); return 1; })()");
  await setStudio({ language: "ru" }); await sleep(150);
  await unhoverCat(); await sleep(120);
  const clickCat = async () => ev(`(() => { const sc = __studio.scene, host = document.getElementById('scene'), r = host.getBoundingClientRect(), pt = sc.catPoint(); host.dispatchEvent(new MouseEvent('click', { clientX: r.left + pt.x, clientY: r.top + pt.y, bubbles: true })); return [...document.querySelectorAll('.card.flash .card-title')].map((x) => x.textContent); })()`);
  const flashed = await clickCat();
  check("кот: клик открывает тот же чат, что и человек", flashed.length === 1 && flashed[0] === LONG_RU, JSON.stringify(flashed));
  await sleep(800);
  await ev("(() => { document.querySelector('#tags .tag[data-id=\"a\"]').click(); return 1; })()");
  const flashedTag = await ev("[...document.querySelectorAll('.card.flash .card-title')].map((x) => x.textContent)");
  check("человек: клик по подписи открывает тот же чат", flashedTag.length === 1 && flashedTag[0] === LONG_RU, JSON.stringify(flashedTag));
  await sleep(800);

  // ответили первому — кот идёт ко второму
  const workA = `[{ id: 'a', project: 'Voxly', title: ${JSON.stringify(LONG_RU)}, state: 'working', action: 'Пишет код', since: ${BASE} - 300000, waiting_since: 0, subagents: 0 }, { id: 'b', project: 'Maestro', title: 'Сводка задач', state: 'waiting', action: 'Ждёт ответа', since: ${BASE} - 200000, waiting_since: ${BASE} - 5 * 60000, subagents: 0 }]`;
  await emitAgents(workA);
  const arrivedB = await waitFor("(() => { const s = __studio.scene, c = s.catState; return !!(c && c.target === 'b' && !c.path && c.mode === 'sit' && c.goal && Math.abs(c.at.x - c.goal.x) < 0.2 && Math.abs(c.at.y - c.goal.y) < 0.2); })()");
  check("кот: ответили первому — у второго", arrivedB, await ev("JSON.stringify({ target: __studio.scene.catState?.target, at: __studio.scene.catState?.at, goal: __studio.scene.catState?.goal })"));
  await snapClip("cat-04-second-waits", "#scene");

  // ответили второму — кот возвращается на ковёр
  const bothWorking = `[{ id: 'a', project: 'Voxly', title: ${JSON.stringify(LONG_RU)}, state: 'working', action: 'Пишет код', since: ${BASE} - 300000, waiting_since: 0, subagents: 0 }, { id: 'b', project: 'Maestro', title: 'Сводка задач', state: 'working', action: 'Пишет код', since: ${BASE} - 200000, waiting_since: 0, subagents: 0 }]`;
  await emitAgents(bothWorking);
  const backRug = await waitFor("(() => { const s = __studio.scene, c = s.catState, L = s.L; return !!(c && !c.target && !c.path && c.mode === 'sleep' && Math.abs(c.at.x - L.cat.x) < 0.2 && Math.abs(c.at.y - L.cat.y) < 0.2); })()");
  check("кот: ответили второму — вернулся на ковёр и спит", backRug, await ev("JSON.stringify({ target: __studio.scene.catState?.target, at: __studio.scene.catState?.at, rug: __studio.scene.L.cat })"));
  await snapClip("cat-05-rug", "#scene");

  // спящий кот: без подсказки и без клика
  const sleepHover = await hoverCat();
  const sleepClick = await clickCat();
  check("кот: спящий не нажимается и без подсказки", sleepHover.hidden && sleepHover.text === "" && sleepClick.length === 0, JSON.stringify({ sleepHover, sleepClick }));

  // спокойный режим: сразу на месте, без ходьбы
  await setStudio({ reducedMotion: "on" });
  await emitAgents(twoWaiting);
  await sleep(350);
  const stillA = await ev("(() => { const s = __studio.scene, c = s.catState; return { still: s.still, timer: s.timer, target: c?.target, path: !!c?.path, at: c?.at, goal: c?.goal, mode: c?.mode }; })()");
  check("спокойный режим: кот сразу у первого, без ходьбы и таймера", stillA.still && stillA.timer === 0 && stillA.target === "a" && !stillA.path && stillA.mode === "sit" && Math.abs(stillA.at.x - stillA.goal.x) < 0.2 && Math.abs(stillA.at.y - stillA.goal.y) < 0.2, JSON.stringify(stillA));
  await snapClip("cat-06-still", "#scene");
  await emitAgents(workA); await sleep(350);
  const stillB = await ev("(() => { const s = __studio.scene, c = s.catState; return { target: c?.target, path: !!c?.path, at: c?.at, goal: c?.goal, timer: s.timer, still: s.still }; })()");
  check("спокойный режим: после ответа сразу у второго", stillB.still && stillB.timer === 0 && stillB.target === "b" && !stillB.path && Math.abs(stillB.at.x - stillB.goal.x) < 0.2 && Math.abs(stillB.at.y - stillB.goal.y) < 0.2, JSON.stringify(stillB));
  await setStudio({ reducedMotion: "off" });

  // ---------- подписи на всех местах: большое окно ----------
  const CHECK_LABELS = `(hostSel, tagsSel, fullTitle) => {
    const host = document.querySelector(hostSel), tags = [...document.querySelectorAll(tagsSel + ' .tag')];
    const cv = host.querySelector('canvas'), u = parseFloat(cv.style.width) / (cv.width / 1.5), hr = host.getBoundingClientRect();
    const rows = tags.map((t) => { const r = t.getBoundingClientRect(); return { id: t.dataset.id, r, l: r.left, t: r.top, w: r.width, h: r.height, sofa: t.classList.contains('on-hover'), st: (t.className.match(/is-(\\w+)/) || [])[1], title: t.title, text: t.querySelector('.ellipsis') }; });
    const visible = rows.filter((x) => !x.sofa);
    const issues = [];
    for (let i = 0; i < visible.length; i++) {
      const a = visible[i];
      if (a.l < hr.left - 1 || a.t < hr.top - 1 || a.l + a.w > hr.right + 1 || a.t + a.h > hr.bottom + 1) issues.push('край:' + a.id);
      for (let j = i + 1; j < visible.length; j++) {
        const b = visible[j], ox = Math.min(a.l + a.w, b.l + b.w) - Math.max(a.l, b.l), oy = Math.min(a.t + a.h, b.t + b.h) - Math.max(a.t, b.t);
        if (ox > 0.6 && oy > 0.6) issues.push('подписи:' + a.id + '/' + b.id);
      }
      {
        const px = (a.l + a.w / 2 - hr.left) / u, py = (a.t + a.h / 2 - hr.top) / u + 5.5;
        const top = a.st === 'waiting' ? py - 48 : py - 41, box = { l: hr.left + (px - 19) * u, r: hr.left + (px + 19) * u, t: hr.top + top * u, b: hr.top + (py - 13.5) * u };
        const ox = Math.min(a.l + a.w, box.r) - Math.max(a.l, box.l), oy = Math.min(a.t + a.h, box.b) - Math.max(a.t, box.t);
        if (ox > 0.6 && oy > 0.6) issues.push('лицо/руки:' + a.id);
      }
    }
    const long = visible.find((x) => x.title.startsWith(fullTitle));
    let cut = null;
    if (long) { const cs = getComputedStyle(long.text); cut = { scroll: long.text.scrollWidth, client: long.text.clientWidth, overflow: cs.textOverflow, max: getComputedStyle(long.text.parentElement).maxWidth, titleFull: long.title.includes(fullTitle) }; }
    return { count: rows.length, desk: visible.length, sofa: rows.length - visible.length, issues, cut, cursor: host.style.cursor };
  }`;
  await setStudio({ language: "ru", reducedMotion: "off" });
  const eight = `((base) => Array.from({ length: 8 }, (_, i) => { const st = ['waiting', 'working', 'waiting', 'working', 'waiting', 'working', 'done', 'done'][i]; return { id: 's' + i, project: 'P' + i, title: ${JSON.stringify(NAMES)}[i], state: st, action: 'Ждёт разрешения: npm run build', lastMessage: 'Готово', since: base - 300000, waiting_since: st === 'waiting' ? base - (12 - i) * 60000 : 0, subagents: 0 }; }))(${BASE})`;
  await emitAgents(eight);
  await waitFor("__studio.store.agents.length === 8 && [...__studio.scene.actors.values()].filter(a => a.place && !a.goal).length >= 8", 12000);
  await sleep(600);
  const labStudioRu = await ev(`(${CHECK_LABELS})('#scene', '#tags', ${JSON.stringify(LONG_RU)})`);
  check("большое окно: подписи на всех местах не перекрывают лица/руки/друг друга (ru)", labStudioRu.count >= 7 && labStudioRu.issues.length === 0 && labStudioRu.cut && labStudioRu.cut.overflow === "ellipsis" && labStudioRu.cut.titleFull, JSON.stringify(labStudioRu));
  await snapClip("seats-studio-ru", "#scene");
  await send("Page.navigate", { url: pathToFileURL(path.join(uiDir, "studio.html")).href }); await sleep(1200);
  await setStudio({ language: "en", reducedMotion: "off" });
  const eightEn = `((base) => Array.from({ length: 8 }, (_, i) => { const st = ['waiting', 'working', 'waiting', 'working', 'waiting', 'working', 'done', 'done'][i]; return { id: 's' + i, project: 'P' + i, title: ${JSON.stringify(NAMES_EN)}[i], state: st, action: 'Waiting for permission: npm run build', lastMessage: 'Done', since: base - 300000, waiting_since: st === 'waiting' ? base - (12 - i) * 60000 : 0, subagents: 0 }; }))(${BASE})`;
  await emitAgents(eightEn);
  await waitFor("__studio.store.agents.length === 8 && [...__studio.scene.actors.values()].filter(a => a.place && !a.goal).length >= 8", 12000);
  await sleep(600);
  const labStudioEn = await ev(`(${CHECK_LABELS})('#scene', '#tags', ${JSON.stringify(LONG_EN)})`);
  check("большое окно: подписи на всех местах (en)", labStudioEn.issues.length === 0 && labStudioEn.cut && labStudioEn.cut.overflow === "ellipsis" && labStudioEn.cut.titleFull, JSON.stringify(labStudioEn));
  await snapClip("seats-studio-en", "#scene");

  // контакт-лист обликов
  const looksInfo = await ev(`(() => {
    const seen = new Set(); for (let i = 0; i < 40; i++) seen.add(JSON.stringify(MaestroOffice.look('chat-' + i)));
    const box = document.createElement('div'); box.id = 'looksSheet'; box.style.cssText = 'position:fixed;inset:0;z-index:99999;background:#f4eee3;display:flex;flex-wrap:wrap;gap:14px;padding:22px;align-content:flex-start';
    for (let i = 0; i < 10; i++) { const cell = document.createElement('div'); cell.style.cssText = 'width:130px;text-align:center;font:12px sans-serif;color:#222'; const p = MaestroOffice.person('chat-' + i, ['working', 'waiting', 'working', 'error', 'waiting'][i % 5], 78); const cap = document.createElement('div'); cap.textContent = 'chat-' + i; cell.append(p, cap); box.append(cell); }
    document.body.append(box); return { distinct: seen.size, sheet: !!document.getElementById('looksSheet') };
  })()`);
  await sleep(250);
  await snap("looks");
  check("облики: 10 разных на контакт-листе", looksInfo.sheet && looksInfo.distinct >= 8, JSON.stringify(looksInfo));
  await ev("(() => { const b = document.getElementById('looksSheet'); if (b) b.remove(); return 1; })()");

  // ---------- остров: подписи на всех местах, ru и en ----------
  for (const lang of ["ru", "en"]) {
    await send("Emulation.setDeviceMetricsOverride", { width: 1536, height: 864, deviceScaleFactor: 1.25, mobile: false });
    await send("Page.navigate", { url: pathToFileURL(path.join(uiDir, "index.html")).href });
    await sleep(1200);
    await ev(`(() => { const m = __maestro; m.setTab('home'); m.setMode('open'); m.emit({ type: 'settings', value: { language: '${lang}', skin: 'black', reducedMotion: 'off', music: false, agents: true, shelf: true, hud: true } }); m.emit({ type: 'agents', list: ${mk(5, ["waiting", "working", "waiting", "working", "error"], lang === "ru" ? NAMES : NAMES_EN)} }); return 1; })()`);
    await waitFor("document.querySelectorAll('#studioTags .tag').length === 5", 12000);
    await sleep(700);
    await ev("__maestro.jumpToTarget()"); await sleep(300);
    const labels = await ev(`(${CHECK_LABELS})('#studio', '#studioTags', ${JSON.stringify(lang === "ru" ? LONG_RU : LONG_EN)})`);
    check("остров (" + lang + "): подписи на всех местах без перекрытий", labels.count === 5 && labels.issues.length === 0 && labels.cut && labels.cut.overflow === "ellipsis" && labels.cut.titleFull, JSON.stringify(labels));
    await snapIsland("seats-island-" + lang);
  }

  const errs = cdp.errors.filter((e) => !/favicon/i.test(e));
  check("без ошибок в консоли", errs.length === 0, JSON.stringify(errs));
  cdp.ws.close();
} catch (e) {
  console.error("ОШИБКА:", e && e.stack || e);
  checks.push(false);
} finally {
  try { proc.kill(); } catch {}
  await sleep(300);
  try { fs.rmSync(profile, { recursive: true, force: true }); } catch {}
}
const failed = checks.filter((x) => !x).length;
console.log(failed ? `ПРОВАЛЕНО ${failed} из ${checks.length}` : `ВСЕ ПРОВЕРКИ ПРОШЛИ (${checks.length}), снимки в out/people/`);
process.exit(failed ? 1 : 0);
