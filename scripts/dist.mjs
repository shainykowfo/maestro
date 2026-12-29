// The Tauri CLI wants this folder to exist before the build; src-tauri/build.rs fills it.
import { mkdirSync } from "node:fs";
mkdirSync(new URL("../src-tauri/dist", import.meta.url), { recursive: true });
