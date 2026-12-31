import test from "node:test";
import assert from "node:assert/strict";
import "../js/color.js";
const C = globalThis.MaestroColor;
const hue = (hex) => {
  const [r, g, b] = C.parseHex(hex), hi = Math.max(r, g, b), d = hi - Math.min(r, g, b);
  return d ? ((hi === r ? (g - b) / d : hi === g ? 2 + (b - r) / d : 4 + (r - g) / d) * 60 + 360) % 360 : -1;
};
const wave = (...colors) => C.coverPalette(colors).accent;

test("волна берёт тон обложки и остаётся живой", () => {
  for (const c of ["#8a3d0c", "#6a1ea0", "#0c5f8a", "#8a0c2a", "#1c6b2a"]) {
    const a = wave(c, c, c), [r, g, b] = C.parseHex(a);
    assert.ok(Math.abs(hue(a) - hue(c)) < 4, `${c} → ${a}`);
    assert.ok(C.contrastRatio([r, g, b], [0, 0, 0]) >= 4.5, a);
    assert.ok(Math.max(r, g, b) - Math.min(r, g, b) > 90, "не серая: " + a);
  }
});
test("серая обложка — светлая нейтральная волна", () => {
  const [r, g, b] = C.parseHex(wave("#2a2a2e", "#202024", "#18181c"));
  assert.ok(Math.min(r, g, b) > 200 && Math.max(r, g, b) - Math.min(r, g, b) < 12);
});
test("тёмный фон картинки не красит волну", () => {
  assert.ok(Math.abs(hue(wave("#161829", "#a8481c", "#1e1b2e")) - hue("#a8481c")) < 4);
});
