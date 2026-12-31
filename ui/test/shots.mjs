// Проверка интерфейса Maestro в Edge без окна (CDP): снимки всех состояний в ui/test/shots,
// обрезанный текст, выход за край, размер кнопок, путь режима целиком, случайные действия, тишина в покое.
//   node ui/test/shots.mjs          всё
//   node ui/test/shots.mjs quick    только русский чёрный вид
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawn } from "node:child_process";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const uiDir = path.resolve(here, "..");
const shotsDir = path.join(here, "shots");
fs.mkdirSync(shotsDir, { recursive: true });

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const BROWSERS = [
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
];
const browserPath = BROWSERS.find((p) => fs.existsSync(p));
if (!browserPath) { console.error("Browser not found"); process.exit(1); }

const port = 9400 + (process.pid % 400);
const profile = path.join(os.tmpdir(), "maestro-ui-shots-" + process.pid);
fs.rmSync(profile, { recursive: true, force: true });

const proc = spawn(browserPath, [
  "--headless=new",
  "--enable-gpu", "--use-angle=d3d11", "--ignore-gpu-blocklist",
  "--disable-background-timer-throttling", "--disable-renderer-backgrounding",
  `--remote-debugging-port=${port}`,
  `--user-data-dir=${profile}`,
  "--window-size=1536,864",
  "--force-device-scale-factor=1",
  "--hide-scrollbars",
  "--no-first-run",
  "--no-default-browser-check",
  "--disable-extensions",
  "--disable-sync",
  "--mute-audio",
  "about:blank",
], { stdio: "ignore", windowsHide: true });

async function waitEndpoint() {
  for (let i = 0; i < 100; i++) {
    try {
      const r = await fetch(`http://127.0.0.1:${port}/json/list`);
      if (r.ok) {
        const page = (await r.json()).find((t) => t.type === "page");
        if (page) return page.webSocketDebuggerUrl;
      }
    } catch {}
    await sleep(150);
  }
  throw new Error("CDP endpoint failed");
}

class CDP {
  constructor(url) { this.url = url; this.id = 0; this.pending = new Map(); this.errors = []; }
  open() {
    return new Promise((resolve, reject) => {
      this.ws = new WebSocket(this.url);
      this.ws.onopen = () => resolve();
      this.ws.onerror = () => reject(new Error("ws error"));
      this.ws.onmessage = (m) => {
        const msg = JSON.parse(m.data);
        if (msg.method === "Runtime.consoleAPICalled" && msg.params.type === "error") this.errors.push("console: " + msg.params.args.map((a) => a.value || a.description).join(" "));
        if (msg.method === "Runtime.exceptionThrown") {
          this.errors.push(msg.params?.exceptionDetails?.text || "exception");
        }
        if (msg.id && this.pending.has(msg.id)) {
          const { resolve, reject } = this.pending.get(msg.id);
          this.pending.delete(msg.id);
          if (msg.error) reject(new Error(msg.error.message || JSON.stringify(msg.error)));
          else resolve(msg.result);
        }
      };
    });
  }
  send(method, params = {}) {
    const id = ++this.id;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }
  close() { try { this.ws.close(); } catch {} }
}

const checks = [];
const shots = [];
function check(name, ok, info = "") {
  checks.push({ name, ok: !!ok, info });
  console.log((ok ? "OK   " : "FAIL ") + name + (info ? " — " + info : ""));
}

let cdp;
let exitCode = 0;
try {
  const wsUrl = await waitEndpoint();
  cdp = new CDP(wsUrl);
  await cdp.open();
  const send = (m, p) => cdp.send(m, p);
  await send("Page.enable");
  await send("Runtime.enable");
  await send("Emulation.setDeviceMetricsOverride", { width: 1536, height: 864, deviceScaleFactor: 1.25, mobile: false });
  await send("Page.addScriptToEvaluateOnNewDocument", { source: "localStorage.maestroSeen=1;window.__raf=0;{const r=requestAnimationFrame.bind(window);window.requestAnimationFrame=cb=>r(t=>{window.__raf++;cb(t)})};localStorage.clear()" });
  await send("Page.navigate", { url: pathToFileURL(path.join(uiDir, "index.html")).href });
  await sleep(900);

  const ev = async (expression) => {
    const r = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
    return r.result.value;
  };
  const shot = async (name) => {
    await ev("__maestro.jumpToTarget()");
    await sleep(330);
    const clip = await ev("(() => { const r = document.getElementById('island').getBoundingClientRect(); const p = 24; return { x: r.left - p, y: 0, width: r.width + p * 2, height: r.bottom + p, scale: 1 }; })()");
    const { data } = await send("Page.captureScreenshot", { format: "png", clip });
    fs.writeFileSync(path.join(shotsDir, name + ".png"), Buffer.from(data, "base64"));
    shots.push({ name, w: clip.width, h: clip.height });
  };
  await ev("document.fonts.ready.then(() => 1)");
  check("шрифт Geist загружен", await ev("[...document.fonts].some(f => f.family.includes('Geist') && f.status === 'loaded')"));

  // ---------- состояния ----------
  await ev(`window.__t = (() => {
    const m = __maestro, S = MaestroMock.state, e = (o) => m.emit(o), copy = (o) => JSON.parse(JSON.stringify(o));
    const first = copy(S);
    const media = (on, more) => e({ type: "media", active: "Spotify.exe", players: on ? [{ ...copy(first.media.players[0]), at: Date.now(), playing: true, ...more }] : [] });
    const reset = (skin, language) => {
      Object.assign(S, copy(first));
      m.setTimer(0); m.setWatch('zero'); document.querySelector('[data-clock=timer]').click(); m.setOnboardingOverlay(false); m.setUpdateOverlay(false); m.showVerdict(-1);
      Object.assign(m.store, { ready: null, readyUntil: 0, hud: null, hudUntil: 0, error: null });
      m.setMode("auto"); m.setTab("home");
      e({ type: "update", state: "none" }); e({ type: "ask", list: [] });
      e({ type: "modes", list: S.modes.list, run: null, history: [] });
      e({ type: "agents", list: S.agents }); e({ type: "board", list: S.board }); e({ type: "shelf", list: S.shelf });
      e({ type: "limits", ...S.limits });
      media(true);
      e({ type: "settings", value: { ...S.settings, skin, language, quietFrom: "", quietTo: "" } });
    };
    const open = (tab) => { m.setTab(tab); m.setMode("open"); };
    const run = (n) => { m.invoke("mode.run", { id: "self" }); S.modes.run.startedAt = Date.now() - 74000; MaestroMock.demoSteps(n || 5); };
    const done = () => { run(); MaestroMock.demoDone(); };
    const ask = (o) => e({ type: "ask", list: [{ id: "a" + Math.random(), session: "s", project: "Voxly", expiresAt: Date.now() + 60000, ...o }] });
    const calm = () => e({ type: "agents", list: [] });
    return { m, S, e, copy, media, reset, open, run, done, ask, calm, first };
  })(); 1`);
  const SCENES = [
    ["idle-empty", "__t.media(false); __t.calm()"],
    ["idle-music", "__t.calm()"],
    ["idle-both", "1"],
    ["idle-both-three", "__t.e({type:'agents',list:['waiting','working','working'].map((state, i) => ({ ...__t.S.agents[0], id: 's' + i, state }))})"],
    ["idle-agents-one", "__t.media(false); __t.e({type:'agents',list:[{ ...__t.S.agents[1] }]})"],
    ["idle-agents", "__t.media(false)"],
    ["idle-agents-timer", "__t.media(false); __t.e({type:'agents',list:[{ ...__t.S.agents[1] }]}); __t.m.setTimer(Date.now() + 272000)"],
    ["idle-both-timer", "__t.e({type:'agents',list:[{ ...__t.S.agents[1] }]}); __t.m.setTimer(Date.now() + 272000)"],
    ["idle-music-timer", "__t.calm(); __t.m.setTimer(Date.now() + 272000)"],
    ["idle-timer", "__t.media(false); __t.calm(); __t.m.setTimer(Date.now() + 272000)"],
    ["idle-result", "__t.media(false); __t.calm(); __t.done(); __t.m.showVerdict(-1); __t.m.setMode('auto')"],
    ["hover-player", "__t.m.setMode('hover')"],
    ["hover-agents", "__t.media(false); __t.m.setMode('hover')"],
    ["hover-clock", "__t.media(false); __t.calm(); __t.m.setMode('hover')"],
    ["hover-run", "__t.run(); __t.m.setMode('hover')"],
    ["open-home", "__t.open('home')"],
    ["open-home-quiet", "__t.media(false); __t.calm(); __t.e({type:'limits'}); __t.open('home')"],
    ["open-home-say", "__t.open('home'); document.querySelector('.crew .item-acts .icon-btn').click()"],
    ["open-modes", "__t.open('modes')"],
    ["open-modes-none", "__t.e({type:'modes',list:[],run:null,history:[]}); __t.open('modes')"],
    ["open-modes-pick", "__t.open('modes'); document.querySelectorAll('.mode-chip')[1].click()"],
    ["open-modes-live", "__t.run(); __t.open('modes')"],
    ["open-modes-done", "__t.done(); __t.open('modes')"],
    ["open-modes-failed", "__t.run(); Object.assign(__t.S.modes.run, { state: 'failed', finishedAt: Date.now(), error: 'Claude Code не вошёл в аккаунт. Открой терминал и выполни вход.' }); MaestroMock.demoSteps(3); __t.open('modes')"],
    ["open-modes-history", "__t.done(); __t.done(); __t.open('modes'); [...document.querySelectorAll('.run-head .btn-text')].pop().click()"],
    ["open-board", "__t.open('board')"],
    ["open-shelf", "__t.open('shelf')"],
    ["open-shelf-full", "__t.e({type:'shelf',list:Array.from({length:9},(_, i) => ({ ...__t.S.shelf[i % 2], id: 'f' + i, name: ['photo_2026-12-29.jpg', 'Отчёт за декабрь финальный.pdf'][i % 2] }))}); __t.e({type:'agents',list:__t.S.agents.map((a) => ({ ...a, state: 'working' }))}); __t.open('shelf'); document.querySelectorAll('.file-tile')[1].classList.add('picked'); [...document.querySelectorAll('#shelfBar .btn')].at(-2).click()"],
    ["open-shelf-empty", "__t.e({type:'shelf',list:[]}); __t.open('shelf')"],
    ["open-tools", "localStorage.maestroDays = JSON.stringify(Object.fromEntries([6,5,4,3,2,1,0].map((n, i) => { const d = new Date(); d.setDate(d.getDate() - n); return [[d.getFullYear(), String(d.getMonth() + 1).padStart(2, '0'), String(d.getDate()).padStart(2, '0')].join('-'), [[4, 9, 6, 14, 3, 11, 8][i], 5400000]]; }))); __t.open('tools')"],
    ["open-tools-watch", "__t.open('tools'); document.querySelector('[data-clock=watch]').click(); __t.m.setWatch('go')"],
    ["open-tools-timer", "__t.m.setTimer(Date.now() + 1472000); __t.open('tools')"],
    ["permission", "__t.ask({kind:'permission',tool:'Bash',text:'npm run build -- --release',detail:'Собрать установщик',always:true})"],
    ["permission-edit", "__t.ask({kind:'permission',tool:'Edit',text:'C:\\\\Projects\\\\Voxly\\\\flow.rs',detail:'',always:true})"],
    ["permission-danger", "__t.ask({kind:'permission',tool:'Bash',text:'rm -rf target/debug',danger:true,always:false})"],
    ["question", "__t.ask({kind:'question',questions:[{question:'Какой вид острова оставить по умолчанию?',options:[{label:'Чёрный',description:'Как вырез MacBook, спокойный на любых обоях'},{label:'Цвет обложки',description:'Меняется вместе с музыкой'},{label:'Спросить позже'}]},{question:'Второй?',options:[]}]})"],
    ["question-multi", "__t.ask({kind:'question',questions:[{question:'Что проверить?',multiSelect:true,options:[{label:'Скорость'},{label:'Вид'},{label:'Память'}]}]}); document.querySelector('.q-opt').click()"],
    ["verdict", "__t.done(); __t.m.setMode('auto'); __t.m.showVerdict(60000)"],
    ["work", "__t.run(); __t.m.setMode('auto')"],
    ["ready-chat", "MaestroPriority.CARD_MS = 60000; __t.m.store.ready = { text: 'x', took: 760000, agent: __t.S.agents.find(a => a.state === 'done') }; __t.m.store.readyUntil = Date.now() + 60000; __t.media(true)"],
    ["ready", "__t.m.showLine('Voxly: все проверки прошли, сборка готова к установке')"],
    ["hud-volume", "__t.e({type:'hud',kind:'volume',value:.62})"],
    ["hud-brightness", "__t.e({type:'hud',kind:'brightness',value:.4})"],
    ["hud-charger", "__t.e({type:'hud',kind:'charger',value:.57,on:true})"],
    ["hud-charger-off", "__t.e({type:'hud',kind:'charger',value:.57,on:false})"],
    ["hud-device", "__t.e({type:'hud',kind:'device',text:'AirPods Pro'})"],
    ["error", "__t.e({type:'error',text:'Сочетание Ctrl+Alt+N уже занято другой программой',action:{label:'Открыть настройки',cmd:'openSettings'}})"],
    ["update", "__t.e({type:'update',state:'available',version:'0.3.0'})"],
    ["onboarding", "__t.m.setOnboardingOverlay(true)"],
  ];
  // Обрезанные слова, выход за край, мелкие кнопки — в том, что сейчас видно.
  const AUDIT = `(() => {
    const isl = document.getElementById("island"), r0 = isl.getBoundingClientRect(), bad = [];
    const view = isl.querySelector(".view-" + isl.dataset.state);
    const seen = (el) => { const r = el.getBoundingClientRect(); return r.width > 0 && r.height > 0 && getComputedStyle(el).visibility !== "hidden"; };
    const inScroll = (el) => el.closest(".list-scroll, .run-scroll, .modes, .mode-chips, .q-options");
    for (const el of view.querySelectorAll("*")) {
      if (!seen(el) || el.closest("svg") || el.classList.contains("player-glow")) continue;
      const r = el.getBoundingClientRect();
      if (!inScroll(el) && (r.left < r0.left - 1 || r.right > r0.right + 1 || r.bottom > r0.bottom + 1)) bad.push("за краем: " + (el.id || el.className));
      if (el.tagName === "BUTTON" && !el.matches(".app-chip, .tag") && (r.width < 31.5 || r.height < 31.5)) bad.push("мелкая кнопка " + Math.round(r.width) + "×" + Math.round(r.height) + ": " + (el.id || el.className));
      const text = [...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim());
      if (text && el.scrollWidth > el.clientWidth + 1 && el.clientWidth && !el.closest(".ellipsis") && getComputedStyle(el).overflow !== "visible") bad.push("обрезан: " + el.textContent.slice(0, 40));
      if (text && !inScroll(el)) for (const up of [el.closest(".tile"), el.closest(".btn")]) if (up) { const u = up.getBoundingClientRect(); if (r.right > u.right + 1 || r.bottom > u.bottom + 1) bad.push("вылез из плитки: " + el.textContent.slice(0, 40)); }
      if (text && !el.textContent.includes("undefined") === false) bad.push("undefined: " + (el.id || el.className));
    }
    if (isl.dataset.state === "idle") { const l = [...isl.querySelectorAll(".idle-left > *, .idle-right > *")].filter(seen).map((x) => x.getBoundingClientRect()); l.forEach((a, i) => { if (i && a.left < l[i - 1].right - 1) bad.push("наезд в свёрнутом острове"); }); }
    return [...new Set(bad)];
  })()`;
  const quick = process.argv[2] === "quick";
  for (const [skin, language] of quick ? [["black", "ru"]] : [["black", "ru"], ["black", "en"], ["cover", "ru"]]) {
    for (const [name, code] of SCENES) {
      await ev(`__t.reset("${skin}", "${language}"); ${code}; 1`);
      await shot([name, skin === "cover" && "cover", language === "en" && "en"].filter(Boolean).join("-"));
      const want = name.split("-")[0], state = await ev("__maestro.state"), bad = await ev(AUDIT);
      if (state !== want || bad.length) check(`${name} ${skin} ${language}`, false, `состояние ${state}; ${bad.join("; ")}`);
    }
    check(`все состояния ${skin} ${language}`, !checks.some((c) => !c.ok && c.name.endsWith(`${skin} ${language}`)), SCENES.length + " шт.");
  }

  // ---------- путь режима: запуск → ход → итог → предложение ----------
  await ev(`__t.reset("black", "ru"); __t.calm(); __t.open("modes"); __maestro.clearHistory(); 1`);
  await ev(`document.querySelector('.mode-chip[data-mode="self"]').click(); 1`);
  check("режим запускается одним нажатием и открывает ход", await ev(`__maestro.tab === "modes" && __maestro.state === "open" && __maestro.commandHistory.some(c => c.name === "mode.run" && c.args.id === "self")`));
  await ev(`MaestroMock.demoSteps(4); 1`);
  check("ход виден: шаги и правки", await ev(`document.querySelectorAll("#run .step").length === 4 && document.querySelectorAll("#run .file").length === 1`));
  await ev(`__maestro.setMode("auto"); 1`);
  check("свёрнутый остров показывает работу", await ev(`__maestro.state === "work" && document.querySelector("#workText").textContent.length > 0`));
  await ev(`MaestroMock.demoDone(); 1`);
  check("итог выходит сам", await ev(`__maestro.state === "verdict" && document.querySelector("#viewVerdict").textContent.includes("мигающий монитор")`));
  await ev(`document.querySelector("#viewVerdict .btn-solid").click(); 1`);
  check("«Подробнее» открывает итог и отмечает его увиденным", await ev(`__maestro.state === "open" && __maestro.tab === "modes" && __maestro.commandHistory.some(c => c.name === "run.seen")`));
  await ev(`[...document.querySelectorAll("#run .actions .btn")].find(b => b.textContent === "Открыть чат").click(); 1`);
  check("«Открыть чат» просит программу открыть этот чат", await ev(`__maestro.commandHistory.some(c => c.name === "run.chat" && c.args.run)`));
  await ev(`(() => { const u = [...document.querySelectorAll("#run .btn")].find(b => b.textContent === "Вернуть как было"); u.click(); window.__one = __maestro.commandHistory.some(c => c.name === "run.undo"); u.click(); })(); 1`);
  check("правки возвращаются только со второго нажатия", await ev(`!window.__one && __maestro.commandHistory.some(c => c.name === "run.undo")`));
  await ev(`document.querySelector("#run .card .btn-solid").click(); 1`);
  check("«Сделать» запускает предложение", await ev(`__maestro.store.modes.run.state === "running" && document.querySelector("#run .run-head").textContent.includes("Проверка приложений")`));
  await ev(`MaestroMock.handle("mode.stop"); 1`);
  await ev(`__t.reset("black", "ru"); __t.open("modes"); document.querySelectorAll(".mode-chip")[1].click(); 1`);
  await sleep(60);
  await ev(`document.querySelector("#run .agent-row").click(); 1`);
  check("режим для проекта спрашивает папку", await ev(`__maestro.commandHistory.some(c => c.name === "mode.run" && c.args.folder)`));

  // ---------- случайные действия ----------
  await ev(`__t.reset("black", "ru"); (async () => {
    let seed = 7; const rnd = (n) => (seed = (seed * 1103515245 + 12345) % 2147483648) % n;
    for (let i = 0; i < 1200; i++) {
      const b = [...document.querySelectorAll("button")].filter((x) => x.offsetParent);
      [() => __t.media(rnd(2)), () => __t.m.setMode(["auto", "hover", "open"][rnd(3)]), () => __t.m.setTab(["home", "modes", "board", "shelf", "tools"][rnd(5)]),
        () => __t.run(1 + rnd(5)), () => __t.S.modes.run && MaestroMock.demoDone(), () => b.length && b[rnd(b.length)].click(), () => b.length && b[rnd(b.length)].click(),
        () => __t.ask({ kind: "permission", tool: "Bash", text: "x" }), () => __t.e({ type: "ask", list: [] }), () => __t.e({ type: "hud", kind: "volume", value: rnd(10) / 10 }),
        () => window.dispatchEvent(new KeyboardEvent("keydown", { key: ["Escape", "Enter", " ", "ArrowRight", "1"][rnd(5)] })), () => __t.e({ type: "agents", list: rnd(2) ? __t.first.agents : [] })][rnd(12)]();
      if (i % 40 === 0) await new Promise((r) => setTimeout(r, 5));
    }
  })()`);
  check("1200 случайных действий без ошибок", cdp.errors.length === 0, cdp.errors.slice(0, 3).join(" | "));

  // ---------- покой ----------
  await ev(`__t.reset("black", "ru"); 1`);
  await sleep(1200);
  await ev("window.__raf = 0");
  await sleep(5000);
  const raf = await ev("window.__raf"), alive = await ev("document.getAnimations().length");
  check("в покое скрипт не крутит кадры", raf === 0, `кадров ${raf}, волна ${alive}`);
  check("волна в покое живая и просит звук", await ev(`__maestro.commandHistory.some(c => c.name === "bands" && c.args.on) && document.getAnimations().length > 0`));
  await ev(`__t.media(false); __t.calm(); 1`); await sleep(600);
  check("без музыки и работы всё стоит", (await ev("document.getAnimations().length")) === 0);

  // ---------- большое окно студии ----------
  await send("Emulation.setDeviceMetricsOverride", { width: 1164, height: 701, deviceScaleFactor: 1, mobile: false });
  await send("Page.navigate", { url: pathToFileURL(path.join(uiDir, "studio.html")).href });
  await sleep(1600);
  const errsBefore = cdp.errors.length;
  await ev(`window.__q = (s) => document.querySelector(s); window.__cmd = (n) => MaestroBridge.getHistory().filter((c) => c.name === n).pop();
    MaestroBridge.emitMock({ type: "ask", list: [{ id: "p1", session: "sess-voxly", project: "Voxly", tool: "Bash", text: "npm run build" }] }); 1`);
  await sleep(300);
  const pic = await send("Page.captureScreenshot", { format: "png" });
  fs.writeFileSync(path.join(shotsDir, "studio.png"), Buffer.from(pic.data, "base64"));
  check("студия: карточка каждого чата, счёт дня, часы и неделя", await ev(`document.querySelectorAll(".card").length === __studio.store.agents.length && Number(__q("#dayN").textContent) > 0 && document.querySelectorAll("#hours i").length === 24 && document.querySelectorAll("#week span").length === 7`));
  check("студия: разрешение даётся из карточки", await ev(`__q(".card.is-waiting .btn-solid").click(); JSON.stringify(__cmd("ask.answer").args) === '{"id":"p1","decision":"allow"}'`));
  await ev(`__q(".card.is-working .btn").click(); __q(".say input").value = "проверь ещё раз"; MaestroBridge.emitMock({ type: "agents", list: __studio.store.agents }); 1`);
  check("студия: письмо переживает обновление и уходит чату", await ev(`__q(".say input").value === "проверь ещё раз" && (__q(".say button").click(), __cmd("agent.say").args.text === "проверь ещё раз")`));
  await ev(`MaestroBridge.emitMock({ type: "agents", list: [] }); 1`);
  check("студия: пустая комната объясняет, что делать", await ev(`!!__q(".cards .empty") && !__q(".card")`));
  check("студия без ошибок", cdp.errors.length === errsBefore, cdp.errors.slice(errsBefore, errsBefore + 2).join(" | "));
  const bad = checks.filter((c) => !c.ok);
  fs.writeFileSync(path.join(shotsDir, "index.html"), `<meta charset="utf-8"><style>body{background:#777;font:12px sans-serif;display:flex;flex-wrap:wrap;gap:14px}figure{margin:0}</style>` + shots.map((s) => `<figure><img src="${s.name}.png" width="${s.w / 1.5}"><figcaption>${s.name}</figcaption></figure>`).join(""));
  console.log(bad.length ? `\nНЕ ПРОШЛО: ${bad.length}` : `\nВСЕ ПРОВЕРКИ ПРОШЛИ (${checks.length}), снимков ${shots.length}`);
  exitCode = bad.length ? 1 : 0;
} catch (e) {
  console.error(e);
  exitCode = 1;
} finally {
  if (cdp) cdp.close();
  proc.kill();
  await sleep(400);
  try { fs.rmSync(profile, { recursive: true, force: true }); } catch {}
  process.exit(exitCode);
}
