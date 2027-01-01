// Names the signed installer for the release and writes latest.json, which the app reads to update itself.
//   node scripts/latest.mjs <folder with the nsis bundle>
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const { version } = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
const built = join(process.argv[2], `Maestro_${version}_x64-setup.exe`);
const file = `Maestro-${version}-windows-x64-setup.exe`;
const signature = readFileSync(built + ".sig", "utf8").trim();
const section = readFileSync("CHANGELOG.md", "utf8").split(/^## /m).find((s) => s.startsWith(version + "\n") || s.startsWith(version + "\r\n"));
if (!section) throw new Error(`no ${version} in CHANGELOG.md`);
mkdirSync("out", { recursive: true });
copyFileSync(built, join("out", file));
const where = (f) => `https://github.com/shainykowfo/maestro/releases/download/v${version}/${f}`, platforms = { "windows-x86_64": { signature, url: where(file) } };
const mac = `Maestro-${version}-macos-universal.app.tar.gz`;       // built on GitHub, signed here, see scripts/mac.mjs
if (!existsSync(join("out", mac + ".sig"))) throw new Error(`no signed ${mac}: run scripts/mac.mjs first`);
for (const cpu of ["aarch64", "x86_64"]) platforms["darwin-" + cpu] = { signature: readFileSync(join("out", mac + ".sig"), "utf8").trim(), url: where(mac) };
writeFileSync(join("out", "latest.json"), JSON.stringify({
  version,
  notes: section.split(/\r?\n/).slice(1).join("\n").trim(),
  pub_date: new Date().toISOString(),
  platforms,
}, null, 2));
console.log(`out/${file}, out/latest.json`);
