![Maestro: an island with three Claude Code chats and a music player](docs/media/cover.webp)

# Maestro

An island at the top of your Windows screen for Claude Code and music. It shows which chat is working, which one waits for you and which one is done, and lets you answer without switching windows.

**[Download](https://github.com/shainykowfo/maestro/releases/latest)** · Windows 10/11 · free, MIT · English and Russian

## What it does

![A permission request and a finished chat](docs/media/answer.webp)

- **You see who waits for you.** Every open Claude Code chat gets its own pixel person. They type while Claude works, raise a hand when it needs you and sit down with a coffee when it is done.
- **You answer in the island.** Allow or deny a command, or pick an answer to Claude's question. If you do nothing, Claude Code asks in its own window as usual.
- **It is careful with risky commands.** Deleting files, rewriting git history or sending data out never gets an "Always" button.
- **It tells you when a chat is done.** A card shows how long it took and the last message. One click opens the chat.
- **Your limits are in view.** The 5-hour and weekly usage of your Claude plan is in the corner.

![The island at rest, and the player when you hover](docs/media/island.webp)

- **Music from any player.** Spotify, YouTube in the browser, anything that reports to Windows. Cover, progress, controls, volume, and bars that move with the actual sound.
- **Small things.** A shelf that holds files while you switch windows, a timer, and notices for volume and headphones.
- **It stays out of the way.** It hides in fullscreen games and videos, and clicks next to it go to the window below.

## Keys

| Action | How |
|---|---|
| See the player | Move the mouse to the island |
| Open all chats | Click the island, or `Ctrl+Alt+N` |
| Close | `Esc`, or move the mouse away |
| Allow or deny a request with the keyboard | Set your own keys in Settings |

## Install

Run `Maestro-…-windows-x64-setup.exe` from [Releases](https://github.com/shainykowfo/maestro/releases/latest). The installer is not code-signed, so SmartScreen may warn you: **More info → Run anyway**.

On the first start, Maestro offers to connect to Claude Code. It shows what it will add to `~/.claude/settings.json`, saves a copy of that file, and adds its own hooks next to yours. **Settings → Claude Code** removes them again. Do that before you uninstall Maestro. Music works without connecting anything.

Maestro does not update itself yet. **Settings → About → Check for updates** opens the releases page.

This is an early version. If something does not work, please [open an issue](https://github.com/shainykowfo/maestro/issues).

## Privacy

- Chats, commands and answers stay on your computer. The hook talks to the app through a local Windows pipe.
- Prompts and messages are kept in memory only. The list of open chats is saved without their text.
- The sound is measured for the bars and never recorded.
- There is no account, no server and no telemetry.

## Build from source

You need Node.js 20 or newer, Rust (stable) and the Microsoft C++ Build Tools.

```powershell
git clone https://github.com/shainykowfo/maestro.git
cd maestro
npm install
cargo build --release -p maestro-hook --manifest-path crates/Cargo.toml
mkdir out; copy crates/target/release/maestro-hook.exe out/
npx tauri build --config src-tauri/tauri.release.conf.json
```

The repository also contains the start of a macOS version. It is untested, so there is no Mac download.

## How it is built

Tauri 2 and Rust. A small program, `maestro-hook`, is called by Claude Code and passes events to the app. The interface is plain HTML, CSS and JavaScript without a framework. You can open `ui/index.html` in a browser and see it with sample data.

## License

[MIT](LICENSE). Third-party components are listed in [THIRD_PARTY.md](THIRD_PARTY.md).
