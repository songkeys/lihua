#!/bin/bash
# Installs the disk image in ~/Downloads as somebody does who has never seen Lihua: with the mouse.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd); out=$RUNNER_TEMP/out; mkdir -p "$out"
within() { perl -e 'alarm shift; exec @ARGV' "$@"; }
shot() { screencapture -x "$out/$1.png"; }
mouse() { within 60 "$RUNNER_TEMP/mouse" "$@"; }
marked() { xattr -w com.apple.quarantine "0083;$(printf %x "$(date +%s)");Safari;$(uuidgen)" "$1"; }
swiftc -O "$here/mouse.swift" -o "$RUNNER_TEMP/mouse"

echo "== what a script gets from the Finder here, with somebody else's app"
other=$(ls "$RUNNER_TEMP"/other/*.dmg); marked "$other"
hdiutil attach -quiet -nobrowse -mountpoint "$RUNNER_TEMP/rectangle" "$other"
within 60 osascript -e "tell application \"Finder\" to duplicate (POSIX file \"$RUNNER_TEMP/rectangle/Rectangle.app\" as alias) to folder \"Applications\" of startup disk"
ls -d /Applications/Rectangle.app
hdiutil detach -quiet "$RUNNER_TEMP/rectangle"

echo "== the disk image"
marked ~/Downloads/Lihua.dmg
open ~/Downloads/Lihua.dmg
for _ in $(seq 30); do [ -d /Volumes/Lihua/Lihua.app ] && break; sleep 1; done
sleep 5; shot 1-image
mouse names Finder >"$out/1-image.txt"
mouse drag Finder Lihua.app Applications || mouse drag Finder Lihua Applications
sleep 1; shot 2-dragged
for _ in $(seq 60); do diff -rq /Volumes/Lihua/Lihua.app /Applications/Lihua.app >/dev/null 2>&1 && break; sleep 1; done
diff -rq /Volumes/Lihua/Lihua.app /Applications/Lihua.app && echo "every file of it is in Applications"
shot 3-copied
hdiutil detach /Volumes/Lihua
echo "its mark: $(xattr -p com.apple.quarantine /Applications/Lihua.app)"
spctl --assess --type execute -vv /Applications/Lihua.app

echo "== the first time"
# This waits until somebody has answered.
open /Applications/Lihua.app &
began=$(date +%s)
within 200 "$RUNNER_TEMP/mouse" press com.apple.coreservices.uiagent Open 190 || echo "nobody asks"
echo "asked after $(($(date +%s) - began)) s"; began=$(date +%s)
within 130 "$RUNNER_TEMP/mouse" press Lihua 'Try with Sample Emails' 120
echo "greeted after $(($(date +%s) - began)) s"
sleep 25; shot 6-sample
mouse names Lihua >"$out/6-sample.txt"; grep -c AXButton "$out/6-sample.txt"
ps -axo pid,rss,command | grep '[/]Applications/Lihua.app'
echo "its command: $(within 20 /Applications/Lihua.app/Contents/Resources/nsh/assets/bin/lihua --version)"

echo "== the second time"
osascript -e 'quit app "Lihua"'; sleep 8; pgrep -lf /Applications/Lihua.app
within 30 open /Applications/Lihua.app; sleep 20; shot 7-again
pgrep -lf /Applications/Lihua.app
cp ~/Library/Logs/DiagnosticReports/Lihua* "$out/" 2>/dev/null && echo "::error::it crashed"
find ~/Library/Application\ Support/io.github.songkeys.lihua -name '*.log' -not -name storage.log -exec tail -20 {} +
exit 0
