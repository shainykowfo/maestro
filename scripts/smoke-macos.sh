#!/bin/bash
# Install Maestro from the disk image as a user would, start it, and answer a request through the real hook.
set -euo pipefail
mkdir -p out/smoke
hdiutil attach out/release/*.dmg -mountpoint /tmp/dmg -nobrowse -quiet
cp -R /tmp/dmg/Maestro.app /Applications/; hdiutil detach /tmp/dmg -quiet
APP=/Applications/Maestro.app; BIN=$APP/Contents/MacOS
codesign --verify --deep --strict $APP
lipo -archs $BIN/maestro; lipo -archs $BIN/maestro-hook
shot() { screencapture -x "out/smoke/$1.png" || true; }
alive() { pgrep -f "$BIN/maestro" > /dev/null || { echo "Maestro is not running: $1"; cat ~/Library/Logs/DiagnosticReports/maestro* 2>/dev/null | head -80; exit 1; }; }

swiftc -O scripts/hand.swift -o /tmp/hand
hand() { /tmp/hand "$@" || true; sleep "${PAUSE:-1.5}"; }
event() { printf '%s' "$1" | "$BIN/maestro-hook" hook; }
S=11111111-2222-4333-8444-555555555555
say_() { event "{\"session_id\":\"$S\",\"cwd\":\"$PWD\",$1}"; }
ASK='"hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{"command":"npm run build","description":"Build the site"}'
mkdir -p ~/.claude; echo '{"theme":"dark"}' > ~/.claude/settings.json
osascript -e 'tell application "System Events" to tell every desktop to set picture to "/System/Library/Desktop Pictures/Solid Colors/Teal.png"' || true

# 1. the first start: Connect is pressed with the mouse and the hooks appear next to the old settings
open $APP; sleep 10; alive start; shot 1-start
hand click 193 53; sleep 3; shot 2-connected; hand click 193 53 # Got it
cat ~/.claude/settings.json | head -c 600; echo
grep -q maestro-hook ~/.claude/settings.json && grep -q theme ~/.claude/settings.json || { echo "NOT CONNECTED"; exit 1; }

# 2. a chat works, then asks; the answer goes back through the hook
say_ '"hook_event_name":"SessionStart","source":"startup"'
say_ '"hook_event_name":"UserPromptSubmit","prompt":"Build the site"'
sleep 3; shot 3-working
( say_ "$ASK" > out/smoke/answer.json ) & sleep 4; shot 4-request
hand click -193 170; sleep 1; shot 5-allowed; echo "answer: $(cat out/smoke/answer.json)"
grep -q allow out/smoke/answer.json || { echo "NO ANSWER"; exit 1; }

# 3. hover, open, the keyboard shortcut, Esc
hand move 0 8; shot 6-hover; hand click 0 20; sleep 1; shot 7-open; hand esc; hand move -300 600; shot 8-closed
hand key 45; shot 9-shortcut; hand key 45; alive clicks

# 4. the same with a camera notch
pkill -f "$BIN/maestro" || true; sleep 2
MAESTRO_NOTCH=185x32 "$BIN/maestro" > out/smoke/notch.log 2>&1 &
sleep 6; shot n1-idle; say_ '"hook_event_name":"UserPromptSubmit","prompt":"Build the site"'
sleep 3; shot n2-working; ( say_ "$ASK" > /dev/null ) & sleep 4; shot n3-request; hand click -193 202; hand click 0 20; sleep 1; shot n4-open; alive notch
ps -o %cpu,rss,command -p "$(pgrep -f "$BIN/maestro" | head -1)"
cat "$HOME/Library/Application Support/"*maestro*/*.log 2>/dev/null | tail -20 || true
