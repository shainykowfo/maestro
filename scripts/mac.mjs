// Takes the macOS files of this version from the last successful build on GitHub and signs the update with the local key.
//   node scripts/mac.mjs <tauri.js>      needs gh and TAURI_SIGNING_PRIVATE_KEY
import { execFileSync as run } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";

const { version } = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8")), repo = ["-R", "shainykowfo/maestro"];
const [last] = JSON.parse(run("gh", ["run", "list", ...repo, "--workflow", "release.yml", "--status", "success", "--limit", "1", "--json", "databaseId"], { encoding: "utf8" }));
if (!last) throw new Error("no successful macOS build");
mkdirSync("out", { recursive: true });
for (const f of [`Maestro-${version}-macos-universal.dmg`, `Maestro-${version}-macos-universal.app.tar.gz`]) rmSync(join("out", f), { force: true });
run("gh", ["run", "download", String(last.databaseId), ...repo, "-n", "release-macos", "-D", "out"], { stdio: "inherit" });
const app = join("out", `Maestro-${version}-macos-universal.app.tar.gz`);
if (!existsSync(app)) throw new Error(`the last macOS build is not ${version}`);
// `tauri build` takes the path of the key from TAURI_SIGNING_PRIVATE_KEY, `signer sign` wants it as -f
const { TAURI_SIGNING_PRIVATE_KEY: key, TAURI_SIGNING_PRIVATE_KEY_PASSWORD: password = "", ...env } = process.env;
run(process.execPath, [process.argv[2], "signer", "sign", "-f", key, `--password=${password}`, app], { stdio: ["ignore", "ignore", "inherit"], env });
if (!existsSync(app + ".sig")) throw new Error("the macOS update is not signed");
