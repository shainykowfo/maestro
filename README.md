![Maestro in 20 seconds: a request is answered in the island, a chat gets a message, files become one PDF, and the studio window shows the day](docs/media/maestro-demo.webp)

# Maestro

A small studio at the top of your screen, on Windows and on the Mac, where every Claude Code chat has a desk. You see who is working, who waits for you and who is done, and you answer without switching windows. It also controls your music.

**[Download](https://github.com/shainykowfo/maestro/releases/latest)** · Windows 10/11 and macOS 13+ · free, MIT · English and Russian

## What it does

![A permission request and a finished chat](docs/media/answer.webp)

- **You see who waits for you.** Each chat is a person at a desk. They type while Claude works, stand up and raise a hand when it needs you, and take a coffee to the sofa when it is done. Subagents show up as small robots on the desk. Click anyone to open that chat.
- **You answer in the island.** It opens with the exact command. Allow or deny it, or pick an answer to Claude's question. If you do nothing, Claude Code asks in its own window as usual.
- **You write to a chat while it works.** Send a line from the island, and Claude gets it when the current answer ends, then carries on.
- **You see how far it is.** When Claude keeps a to-do list, the chat shows it: 3 of 6, and the step it is on.
- **It is careful with risky commands.** Deleting files, rewriting git history or sending data out never gets an "Always" button.
- **It tells you when a chat is done.** A card shows how long it took and the last message. One click opens the chat.
- **Your limits are in view.** The 5-hour and weekly usage of your Claude plan is in the corner, on the studio's wall clock and in the folded island. Claude Code reports these numbers only from the terminal, so they appear once you have used it there.

![The island at rest, and the player when you hover](docs/media/island.webp)

- **Volume and brightness, shown once (Windows).** The island shows volume, screen brightness, headphones and the charger. The Windows indicator stays hidden while Maestro shows its own, or turn this off in Settings → Volume & brightness.
- **Music from any player.** Spotify, YouTube in the browser, anything that reports to Windows. On a Mac: Spotify and Apple Music. Cover, progress, controls and volume. On Windows the bars move with the actual sound.
- **Modes.** Jobs you give Claude often, one Markdown file each. Click one, and the island shows its steps, the files it changed and the result, with a button to undo.
- **A shelf for files.** Drop files on the island, drag them out where you need them. Shrink pictures, turn them into JPG or one PDF, pack everything into a ZIP, or hand a file to a chat. The originals stay as they are.
- **Tasks.** A list of prepared tasks from a folder you choose.
- **Tools.** A timer and a stopwatch, a quick note that goes to a Markdown file, a "keep awake" switch, processor and memory load, and how many answers Claude finished today and this week.
- **A real day outside.** The studio's windows follow your clock: morning, dusk, night.

![Modes and tools](docs/media/modes.webp)

- **It fits the notch.** On a MacBook the island grows out of the camera notch.
- **It stays out of the way.** It hides in fullscreen games and videos, and clicks next to it go to the window below.

## The big window

![The studio window: the room, a card for each chat, and the day in numbers](docs/media/studio.webp)

The arrow button in the island opens the studio in a window of its own. Each chat has a card with its plan, and you allow, answer or write right there. On the right is your day: working time by hour, the week, your projects and what got done.

## Your own modes

**Modes → Add three modes** creates `Documents/Maestro modes` with three examples. Each mode is one Markdown file. The top says how to run it, the text below is the job:

```markdown
---
name: Project review
about: Goes through the project like a new user and names three fixes
icon: loupe
access: read
minutes: 15
---
Go through this project as someone who opens it for the first time. Read only, change nothing.
```

`access: read` only looks, `access: edit` may change files in the project. Add `folder:` to always run in one place; without it Maestro asks which project. Modes use your own Claude Code and count toward its limits.

## Keys

| Action | How |
|---|---|
| See the player or the studio | Move the mouse to the island |
| Open all chats | Click the island, or `Ctrl+Alt+N` (`Control+Option+N` on a Mac) |
| Close | `Esc`, or move the mouse away |
| Allow or deny a request with the keyboard | Set your own keys in Settings |

## Install

**Windows.** Run `Maestro-…-windows-x64-setup.exe` from [Releases](https://github.com/shainykowfo/maestro/releases/latest). The installer is not code-signed, so SmartScreen may warn you: **More info → Run anyway**.

**Mac.** Open `Maestro-…-macos-universal.dmg` and drag Maestro to Applications. It runs on Apple and Intel Macs. The app is not signed with a paid Apple certificate, so the first start is blocked: open **System Settings → Privacy & Security**, scroll down and press **Open Anyway**. macOS asks once whether Maestro may control Spotify or Music; the player needs it.

On the first start, Maestro offers to connect to Claude Code. It shows what it will add to `~/.claude/settings.json`, saves a copy of that file, and adds its own hooks next to yours. **Settings → Claude Code** removes them again. Uninstalling Maestro on Windows removes them too; on a Mac press **Disconnect** there before you delete the app. Music works without connecting anything.

**Settings → About → Check** looks for a new version here, downloads it and installs it with one more click. Updates are signed, and nothing restarts until you press the button.

This is an early version. If something does not work, please [open an issue](https://github.com/shainykowfo/maestro/issues).

## Privacy

- Chats, commands and answers stay on your computer. The hook talks to the app through a local pipe (a local socket on a Mac).
- Prompts and messages are kept in memory only. The list of open chats is saved without their text. For the day's numbers Maestro stores the time, the length and the project name of each answer.
- The sound is measured for the bars and never recorded.
- There is no account, no server and no telemetry. The only requests to the internet are the version check, when you press the button, and on a Mac the cover of the current Spotify track.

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

For macOS, see `.github/workflows/release.yml`: the same steps, run on a Mac.

## How it is built

Tauri 2 and Rust. A small program, `maestro-hook`, is called by Claude Code and passes events to the app. The interface is plain HTML, CSS and JavaScript without a framework. You can open `ui/index.html` in a browser and see it with sample data.

## License

[MIT](LICENSE). Third-party components are listed in [THIRD_PARTY.md](THIRD_PARTY.md).
