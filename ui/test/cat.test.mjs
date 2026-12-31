// Чистый выбор чата для кота: кто из ждущих ждёт дольше всех.
// Запуск: node --test ui/test/*.test.mjs
import test from "node:test";
import assert from "node:assert/strict";
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
require("../js/office.js");
const { catPick } = globalThis.MaestroOffice;

const wait = (id, waitingSince, extra) => ({ id, state: "waiting", waitingSince, seated: true, ...extra });

test("кот: никто не ждёт — спит", () => {
  assert.equal(catPick([]), null);
  assert.equal(catPick([{ id: "a", state: "working", waitingSince: 0, seated: true }]), null);
});

test("кот: один ждёт — идёт к нему", () => {
  assert.deepEqual(catPick([wait("a", 100)]), { id: "a", waitingSince: 100 });
});

test("кот: двое ждут — к тому, кто начал ждать раньше", () => {
  assert.equal(catPick([wait("a", 200), wait("b", 100)]).id, "b");
  assert.equal(catPick([wait("a", 100), wait("b", 200)]).id, "a");
});

test("кот: равное время — выбор постоянный при любом порядке", () => {
  const first = catPick([wait("a", 100), wait("b", 100)]);
  const second = catPick([wait("b", 100), wait("a", 100)]);
  assert.equal(first.id, "a");
  assert.equal(second.id, first.id);
});

test("кот: ответили первому — идёт ко второму", () => {
  const list = [wait("a", 100), wait("b", 200)];
  assert.equal(catPick(list).id, "a");
  assert.equal(catPick([{ ...list[0], state: "working" }, list[1]]).id, "b");
});

test("кот: чат без места в студии пропускается", () => {
  assert.equal(catPick([wait("a", 50, { seated: false }), wait("b", 100)]).id, "b");
  assert.equal(catPick([wait("a", 50, { seated: false })]), null);
});

test("облики: тот же чат — тот же облик, разных обликов не меньше 8", () => {
  const { look } = globalThis.MaestroOffice;
  assert.deepEqual(look("chat-42"), look("chat-42"));
  const seen = new Set(Array.from({ length: 40 }, (_, i) => JSON.stringify(look("chat-" + i))));
  assert.ok(seen.size >= 8, "обликов: " + seen.size);
});
