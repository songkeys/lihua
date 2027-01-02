#!/bin/bash
# float-mac.sh <folder with Lihua.app.tar.gz> [<folder with another interface>]: what an assistant is sending, on a real
# screen with a real mouse: over other apps, without taking the keyboard from them, and pressed at the first click.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd); out=$RUNNER_TEMP/out; mkdir -p "$out"
shot() { screencapture -x "$out/$1.png"; }
mouse() { perl -e 'alarm shift; exec @ARGV' 60 "$RUNNER_TEMP/mouse" "$@"; }
say() { echo "$1: in front $(mouse front), its text $(mouse text TextEdit)"; }
count() { mouse do Lihua "Count Down"; sleep 1.5; }
swiftc -O "$here/mouse.swift" -o "$RUNNER_TEMP/mouse"
sw_vers -productVersion; system_profiler SPDisplaysDataType | grep Resolution
tar -xzf "$1"/Lihua.app.tar.gz -C "$RUNNER_TEMP"; app=$RUNNER_TEMP/Lihua.app
[ "${2:-}" ] && { cp -R "$2"/* "$app/Contents/Resources/nsh/"; echo "with another interface"; }
/usr/libexec/PlistBuddy -c 'Add :LSEnvironment dict' -c "Add :LSEnvironment:LIHUA_DEV string try" "$app/Contents/Info.plist"
codesign --force --deep --sign - "$app" 2>&1 | tail -1
open "$app"
mouse press Lihua 'Try with Sample Emails' 60
sleep 4; mouse do Lihua Settings; sleep 2; mouse do Lihua Devtools; sleep 2; shot 0-devtools

echo "== over another app"
printf 'Words of the user.\n%.0s' $(seq 60) >"$RUNNER_TEMP/notes.txt"
open -a TextEdit "$RUNNER_TEMP/notes.txt"; sleep 4
osascript -e 'tell application "TextEdit" to activate' -e 'tell application "TextEdit" to set bounds of window 1 to {0, 30, 1900, 1000}'; sleep 1
say "before"
count; say "it counts"; shot 1-counts
mouse windows Lihua
osascript -e 'tell application "System Events" to keystroke "typed meanwhile "'; sleep 1; say "typed"

echo "== a click beside it"
read -r x y < <(mouse where Lihua Stop | sed -E 's/.* at ([0-9]+),([0-9]+)$/\1 \2/'); echo "Stop is at $x,$y"
mouse at $((x - 300)) $((y - 250)); sleep 1; say "clicked $((x - 300)),$((y - 250)), inside of its window"

echo "== the first click on Stop"
mouse touch Lihua Stop; sleep 0.6; say "stopped"; shot 2-stopped
mouse names Lihua | grep -n "Not sent\|Edit, Saturday\|Edit " | head -5

echo "== unfolded, and sent at once"
count; say "another"; mouse touch Lihua 'Claude Code to'; sleep 1; say "unfolded"; shot 3-unfolded
mouse where Lihua Stop; mouse touch Lihua 'Send Now'; sleep 0.8; say "sent"; shot 4-sent
sleep 6; shot 5-gone; mouse windows Lihua

echo "== changed after it was stopped"
change() {
  mouse touch Lihua Stop; sleep 1.2; mouse order Lihua; mouse touch Lihua Edit
  for _ in 1 2 3 4 5 6; do sleep 0.3; mouse order Lihua; done
  shot "$1"; osascript -e 'tell application "System Events" to keystroke "Written at once. "'; sleep 1; echo "typed into: $(mouse text Lihua) | $(mouse text TextEdit)"; shot "$1-written"
}
count; change 6-edit
mouse close Lihua 'Saturday'; sleep 1; osascript -e 'tell application "TextEdit" to activate'; sleep 1; mouse order Lihua

echo "== with the main window alone behind"
count; mouse close Lihua Settings; sleep 1; osascript -e 'tell application "TextEdit" to activate'; sleep 1; change 7-main
mouse close Lihua 'Saturday'; sleep 1; osascript -e 'tell application "TextEdit" to activate'; sleep 1

echo "== with no other window"
osascript -e 'tell application "Lihua" to activate'; sleep 1; osascript -e 'tell application "System Events" to keystroke "," using command down'; sleep 2; mouse do Lihua Devtools; sleep 1
osascript -e 'tell application "TextEdit" to activate'; sleep 1; count; mouse close Lihua Settings; mouse close Lihua Lihua; sleep 1; change 8-alone
mouse close Lihua 'Saturday'; sleep 1; mouse order Lihua

echo "== over an app in full screen"
open "$app"; sleep 2; osascript -e 'tell application "System Events" to keystroke "," using command down'; sleep 2; mouse do Lihua Devtools; sleep 1
count; osascript -e 'tell application "TextEdit" to activate'; sleep 1; mouse full TextEdit on; sleep 4; say "full screen"; mouse order Lihua; shot 9-full
mouse touch Lihua Stop; sleep 0.6; say "stopped"; shot 9-full-stopped
mouse full TextEdit off; sleep 3
cp ~/Library/Logs/DiagnosticReports/Lihua* "$out/" 2>/dev/null && echo "::error::it crashed"
find ~/Library/Application\ Support/io.github.songkeys.lihua -name 'app.log' -exec tail -20 {} +
exit 0
