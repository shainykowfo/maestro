// Тесты интерфейса: словарь RU/EN и кириллица в HTML только с признаком перевода.
// Запуск: node ui/test/i18n.test.mjs
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const I = require("../js/i18n.js");
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const CYR = /[А-Яа-яЁё]/;

let passed = 0;
function test(name, fn) { fn(); passed++; console.log("OK   " + name); }

test("набор ключей ru и en совпадает", () => {
  const ru = Object.keys(I.dict.ru).sort();
  const en = Object.keys(I.dict.en).sort();
  assert.deepEqual(ru, en);
  assert.ok(ru.length > 0);
});

test("в английских значениях словаря нет кириллицы", () => {
  for (const [key, value] of Object.entries(I.dict.en)) {
    assert.ok(!CYR.test(value), `en.${key}: ${JSON.stringify(value)}`);
  }
});

const VOID = new Set(["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr"]);

function attrsOf(raw) {
  const attrs = {};
  const re = /([^\s=/>]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+)))?/g;
  let m;
  while ((m = re.exec(raw))) attrs[m[1].toLowerCase()] = m[2] ?? m[3] ?? m[4] ?? "";
  return attrs;
}

test("в ui/*.html вся кириллица стоит на элементах с признаком перевода", () => {
  const files = fs.readdirSync(root).filter((f) => f.endsWith(".html"));
  assert.ok(files.length > 0);
  for (const file of files) {
    const html = fs.readFileSync(path.join(root, file), "utf8").replace(/<!--[\s\S]*?-->/g, "");
    const stack = [];
    let i = 0;
    while (i < html.length) {
      if (html[i] === "<") {
        const end = html.indexOf(">", i + 1);
        if (end < 0) break;
        const tag = html.slice(i + 1, end).trim();
        i = end + 1;
        if (!tag || tag[0] === "!" || tag[0] === "?") continue;
        if (tag[0] === "/") {
          const name = tag.slice(1).trim().toLowerCase();
          const at = stack.map((e) => e.name).lastIndexOf(name);
          if (at >= 0) stack.length = at;
          continue;
        }
        const selfClose = tag.endsWith("/");
        const m = tag.match(/^([^\s/>]+)([\s\S]*)$/);
        if (!m) continue;
        const name = m[1].toLowerCase();
        const attrs = attrsOf(m[2]);
        for (const [attr, value] of Object.entries(attrs)) {
          if (!CYR.test(value) || attr.startsWith("data-i18n")) continue;
          assert.ok(attr in attrs || ("data-i18n-" + attr) in attrs || "data-i18n" in attrs,
            `${file}: <${name}> ${attr}="${value}" без data-i18n-${attr}`);
        }
        for (const [attr, value] of Object.entries(attrs)) {
          if (attr.startsWith("data-i18n")) {
            assert.ok(value in I.dict.ru && value in I.dict.en,
              `${file}: ключ перевода ${value} не найден в словаре`);
          }
        }
        if (!selfClose && !VOID.has(name)) stack.push({ name, attrs });
      } else {
        const next = html.indexOf("<", i);
        const text = html.slice(i, next < 0 ? html.length : next);
        i = next < 0 ? html.length : next;
        if (!CYR.test(text)) continue;
        const hasMarker = stack.some((e) => Object.keys(e.attrs).some((a) => a.startsWith("data-i18n")));
        assert.ok(hasMarker, `${file}: кириллица вне элемента с признаком перевода: ${JSON.stringify(text.trim())}`);
      }
    }
  }
});

console.log(`\nALL ${passed} TESTS PASSED`);
