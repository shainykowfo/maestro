# Changelog

## 0.5.1

- The island is no longer cut off at the edges after a second monitor is connected or the screen scale changes.

## 0.5.0

- Maestro now runs on macOS 13 and newer, on Apple and Intel Macs. On a MacBook the island grows out of the camera notch.
- On the Mac: Spotify and Apple Music with covers, keyboard shortcuts, the shelf, modes, tools, and answers to Claude Code.

## 0.4.1

- The Windows volume and brightness indicator no longer blinks at the bottom of the screen: Maestro is the only one you see.
- New settings page "Volume & brightness": one switch decides whether the island replaces the Windows indicator.
- Brightness and volume keys show the level even when it is already at the minimum or maximum.
- Airplane mode and camera notices from Windows stay visible.
- If Maestro is closed by force, the Windows indicator comes back at once.
- "Minimize all windows" no longer hides the island.

## 0.4.0

- The island and its corners are one shape now: no thin line on the sides at 125% or 150% screen scale, and a soft shadow underneath.
- The music bars take their color from the real cover. A browser icon is no longer mistaken for a cover, and black-and-white covers get light bars.
- New: screen brightness, and a notice when the charger is connected or disconnected.
- New: choose who shows volume and brightness, Maestro or Windows. You see one indicator instead of two. When the island is busy or hidden, Windows shows it as usual.
- Volume is visible while a mode is running.
- Bigger, more detailed people in the studio. Ten chats, ten different looks.
- The cat walks over to the chat that has waited for you the longest. Click it to open that chat.
- Updates install with one button.
- Uninstalling Maestro also removes its hooks from Claude Code.

## 0.3.1

- English mode is fully English now: mode reports, the tray, settings, shelf, media and error messages.
- The tray menu changes its language at once.

## 0.3.0

- New: the studio in a window of its own, with a card for each chat, the plan, and your day in numbers.
- New: write to a chat while it works. Claude reads it when the current answer ends.
- New: the plan of each chat, taken from Claude's own to-do list.
- New: the shelf shrinks pictures, turns them into JPG or one PDF, packs a ZIP and hands files to a chat.
- New: a timer dial you set with the wheel, and a stopwatch.
- The studio is redrawn: a bigger room with a view, a sofa, a coffee bar and a cat. New chats come in through the door.
- The folded island shows the running time. A request glows once, and an answer is confirmed with a line.
- "Check for updates" now compares versions.
- A welcome on the first start connects Claude Code in one click.

After the update Maestro refreshes its own entries in `~/.claude/settings.json` once. Your other settings stay as they are.

## 0.2.0

First public version, for Windows.

- A pixel studio at the top of the screen where every open Claude Code chat has a desk: who works, who waits for you, who is done
- Permission requests and questions from Claude can be answered in the island
- A card when a chat finishes, with its last message and a button that opens it
- Music from Spotify, browsers and other players: cover, progress, controls, volume and a live equalizer
- Modes: jobs for Claude that run from the island, with steps, changed files, a result and undo
- A task list, a shelf for files, a timer, quick notes, keep awake, processor and memory load, answers per day
- Volume and device notices
- English and Russian
