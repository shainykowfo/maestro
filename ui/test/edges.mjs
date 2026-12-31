// Края острова на экранах с разным увеличением: чёрное тело без посторонних столбиков, левый и правый край зеркальны.
//   node ui/test/edges.mjs [масштабы…]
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

const port = 9000 + (process.pid % 400);
const profile = path.join(os.tmpdir(), "maestro-ui-edges-" + process.pid);
fs.rmSync(profile, { recursive: true, force: true });

const proc = spawn(browserPath, [
  "--headless=new",
  "--enable-gpu", "--use-angle=d3d11", "--ignore-gpu-blocklist",
  "--disable-background-timer-throttling", "--disable-renderer-backgrounding",
  `--remote-debugging-port=${port}`,
  `--user-data-dir=${profile}`,
  "--window-size=800,600",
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


const bad = [], close = async () => { try { proc.kill(); } catch {} await sleep(400); try { fs.rmSync(profile, { recursive: true, force: true }); } catch {} };
let looked = 0;
try {
  const cdp = new CDP(await waitEndpoint());
  await cdp.open();
  const send = (m, p) => cdp.send(m, p);
  const ev = async (expression) => {
    const r = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
    return r.result.value;
  };
  await send("Page.enable");
  await send("Runtime.enable");
  // Снимок разбираем в самой странице: в каждом ряду чёрное тело — один сплошной кусок, посередине экрана.
  const LOOK = `window.__look = async (b64, strip) => {
    const img = await createImageBitmap(await (await fetch("data:image/png;base64," + b64)).blob());
    const c = new OffscreenCanvas(img.width, img.height), g = c.getContext("2d");
    g.drawImage(img, 0, 0);
    const { data } = g.getImageData(0, 0, c.width, c.height), W = c.width, out = [];
    const body = (x, y) => { const i = (y * W + x) * 4; return strip ? data[i] === 34 && data[i + 1] === 34 && data[i + 2] === 40 : data[i] + data[i + 1] + data[i + 2] === 0; };
    let rows = 0;
    const sides = [];
    for (let y = 0; y < c.height; y++) {
      let l = 0, r = W - 1;
      while (l < W && !body(l, y)) l++;
      if (l === W) break;
      while (!body(r, y)) r--;
      rows++;
      sides.push([y, l, W - 1 - r]);
      for (let x = l; x <= r; x++) if (!body(x, y)) { out.push("ряд " + y + ": чужая точка в столбике " + x); break; }
      // Сразу за сглаженным краем — уже фон, без тёмной полосы и светлой щели.
      if (out.length > 3) break;
    }
    // Прямые бока — точь-в-точь; на скруглении сглаживание может отличаться на одну точку.
    const often = (i) => { const n = {}; sides.forEach((s) => { n[s[i]] = (n[s[i]] || 0) + 1; }); return +Object.keys(n).sort((a, b) => n[b] - n[a])[0]; };
    if (rows > 40 && often(1) !== often(2)) out.push("бока: слева " + often(1) + ", справа " + often(2));
    for (const [y, l, r] of sides) if (Math.abs(l - r) > 1 && out.length < 4) out.push("ряд " + y + ": слева " + l + ", справа " + r);
    return { rows, out };
  }`;
  const scales = process.argv.length > 2 ? process.argv.slice(2).map(Number) : [1, 1.1, 1.25, 1.5, 1.75, 2, 2.25];
  for (const dpr of scales) {
    await send("Emulation.setDeviceMetricsOverride", { width: 752, height: 480, deviceScaleFactor: dpr, mobile: false });
    await send("Page.navigate", { url: pathToFileURL(path.join(uiDir, "index.html")).href });
    await sleep(700);
    await ev(`localStorage.clear(); document.documentElement.classList.add("in-tauri"); __maestro.setOnboardingOverlay(false);
      document.head.insertAdjacentHTML("beforeend", "<style>#island > * { visibility: hidden !important }</style>"); ${LOOK}; 1`);
    for (const back of ["#ffffff", "#808080"]) {
      await ev(`document.documentElement.style.setProperty("background", "${back}", "important"); 1`);
      const look = async (name, keep) => {
        const strip = await ev(`(() => { const i = document.getElementById("island").dataset; return i.state === "idle" && i.idle === "empty"; })()`);
        const { data } = await send("Page.captureScreenshot", { format: "png" });
        // Полоска и тело разного цвета: на границе кадр мог смениться, его пропускаем.
        if (strip !== await ev(`(() => { const i = document.getElementById("island").dataset; return i.state === "idle" && i.idle === "empty"; })()`)) return;
        const r = await ev(`__look(${JSON.stringify(data)}, ${strip})`);
        looked++;
        if (!r.rows) bad.push(`${dpr} ${back} ${name}: острова нет`);
        r.out.forEach((o) => bad.push(`${dpr} ${back} ${name}: ${o}`));
        if (keep || r.out.length) fs.writeFileSync(path.join(shotsDir, `edge-${dpr}-${name}.png`), Buffer.from(data, "base64"));
      };
      const scene = {
        music: `__maestro.emit({ type: "agents", list: [] }); __maestro.setMode("auto")`,
        hud: `__maestro.emit({ type: "hud", kind: "volume", value: .4 })`,
        hover: `__maestro.setMode("hover")`,
        open: `__maestro.setTab("home"); __maestro.setMode("open")`,
        close: `__maestro.setMode("auto")`,
        strip: `__maestro.emit({ type: "media", players: [], active: null }); __maestro.setMode("auto")`,
        back: `__maestro.emit({ type: "media", ...MaestroMock.state.media })`,
      };
      for (const [name, act] of Object.entries(scene)) {
        await ev(act + "; 1");
        for (let i = 0; i < 4; i++) await look(name + "-" + i);
        await ev("__maestro.jumpToTarget(); 1");
        await sleep(60);
        await look(name, back === "#ffffff" && /music|open|strip/.test(name));
      }
    }
  }
  if (cdp.errors.length) bad.push(...cdp.errors);
  cdp.close();
} catch (e) {
  bad.push(String(e.stack || e));
}
await close();
console.log(bad.length ? "ОШИБКИ:\n" + bad.slice(0, 30).join("\n") : `КРАЯ РОВНЫЕ: ${looked} кадров`);
process.exit(bad.length ? 1 : 0);
