#!/bin/bash
# notices-mac.sh <folder with Lihua.app.tar.gz and greenmail.jar>: what macOS shows of new mail, and what its buttons do:
# an invented mailbox, a server of Lihua's for it, somebody at work in another app.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd); got=$(cd "$1" && pwd); out=$RUNNER_TEMP/out; mkdir -p "$out"; cd "$RUNNER_TEMP"
timed() { perl -e 'alarm shift; exec @ARGV' "$@"; }
mouse() { timed 60 ./mouse "$@"; }
notes() { timed 60 ./notes "$@"; }
shot() { screencapture -x "$out/$1.png"; }
keys() { timed 20 osascript -e "tell application \"System Events\" to $1"; }
store=$HOME/Library/Application\ Support/Lihua/lihua.db
of() { sqlite3 -readonly "$store" "select place || case unread when 1 then ', unread' else ', read' end from threads where subject = '$1'"; }
work() { open -a TextEdit; sleep 1; }
quit() { open "$app"; sleep 1.5; keys 'keystroke "q" using command down'; sleep 3; pgrep -lf "$app/Contents/MacOS" && echo "it still runs"; }
# Somebody writes: <kind> <subject> <picture>
told() {
  work; python3 "$here/post.py" "$1" "$2"; notes wait "$2" 40 || { shot "$3-none"; return 1; }
  sleep 0.7; shot "$3"; notes list | grep -v AXMenu >"$out/$3.txt"; cat "$out/$3.txt"
}
swiftc -O "$here/mouse.swift" -o mouse & swiftc -O "$here/notes.swift" -o notes & wait
# GitHub switches it off on its machines. And macOS shows no banners while it takes a display for a shared one.
python3 - <<'PY'
import plistlib, subprocess
loud = {"dndMirrored": False, "dndDisplaySleep": False, "dndDisplayLock": False, "facetimeCanBreakDND": False, "repeatedFacetimeCallsBreaksDND": False, "playSoundsForForwardedNotifications": True}
subprocess.run(["defaults", "write", "com.apple.ncprefs", "dnd_prefs", "-data", plistlib.dumps(loud, fmt=plistlib.FMT_BINARY).hex()], check=True)
PY
launchctl kickstart -k "gui/$(id -u)/com.apple.usernoted"
launchctl load -w /System/Library/LaunchAgents/com.apple.notificationcenterui.plist; sleep 2; pgrep -lf NotificationCenter
sw_vers -productVersion; csrutil status; system_profiler SPDisplaysDataType | grep Resolution
python3 "$here/mail.py" start "$got/greenmail.jar"; python3 "$here/post.py" friend 'The signs for the pier'
tar -xzf "$got/Lihua.app.tar.gz"; app=$RUNNER_TEMP/Lihua.app; lihua=$app/Contents/Resources/nsh/assets/bin/lihua
/usr/libexec/PlistBuddy -c 'Add :LSEnvironment dict' -c "Add :LSEnvironment:LIHUA_DEV string try" "$app/Contents/Info.plist"
[ "${LANGUAGE:-}" ] && defaults write io.github.songkeys.lihua AppleLanguages -array "$LANGUAGE"
sign() { codesign --force --deep --sign - "$@" "$app" 2>&1 | tail -1; }
sign

echo "== a mailbox"
LIHUA_DATA_DIR=$RUNNER_TEMP/server "$lihua" server run --open --any-address >server.log 2>&1 &
sleep 2; cat server.log
timed 90 python3 "$here/typed.py" paper-boat 'The password' -- "$lihua" sign-in anna@example.test --server http://127.0.0.1:8420 --imap 127.0.0.1:3143 --smtp 127.0.0.1:3025 --no-tls --name Anna | tail -5
timed 20 "$lihua" list
printf 'Words of the user.\n%.0s' $(seq 60) >notes.txt; open -a TextEdit notes.txt
# Lihua asks for leave as soon as its user is in it, and macOS asks them once.
open "$app"; mouse where Lihua 'Settings' 60; sleep 5; shot 0-start
notes list | grep -v AXMenu | head -20; notes over Lihua; shot 0-asks; notes do Allow || notes list | grep -v AXMenu; sleep 1
work

echo "== somebody one knows"
(for i in 1 2 3 4 5 6 7 8; do sleep 0.8; shot "1-early-$i"; done) &
told friend 'Tea on the pier' 1-friend || {
  echo "nothing came: the letter is $(of 'Tea on the pier')"; pgrep -lf NotificationCenter
  osascript -e 'display notification "Words" with title "Plain"'; sleep 1.5; shot 1-plain; notes list | grep -v AXMenu | head -30
  ls ~/Library/Logs/DiagnosticReports /Library/Logs/DiagnosticReports
  at=$(/usr/bin/log show --last 3m --style compact --info --debug --predicate 'process == "usernoted" AND eventMessage BEGINSWITH "Presenting <NotificationRecord app:\"io.github.songkeys.lihua\""' 2>/dev/null | tail -1 | cut -c1-19); echo "presented at $at"
  /usr/bin/log show --start "$at" --end "$(date -j -v+4S -f '%Y-%m-%d %H:%M:%S' "$at" '+%Y-%m-%d %H:%M:%S')" --style compact --info --debug --predicate 'process == "NotificationCenter" OR process == "usernoted"' 2>/dev/null | grep -v -i "widget\|chrono\|weather" | cut -c12-420 | head -150
  exit 1
}
notes over 'Tea on the pier'; shot 1-friend-over; notes list >"$out/1-friend-over.txt"
notes do Done; sleep 1.5; echo "in front $(mouse front), the letter is $(of 'Tea on the pier')"; notes gone 'Tea on the pier' 5

echo "== somebody new"
told stranger 'A question about your talk' 2-stranger; notes do Welcome; sleep 1.5; echo "in front $(mouse front), the letter is $(of 'A question about your talk')"

echo "== a code"
pbcopy </dev/null; told code 'Your sign-in code' 3-code; notes do 'Copy Code'; sleep 1; echo "in front $(mouse front), copied '$(pbpaste)'"

echo "== a company"
told machine 'A third-party app was added' 4-machine; notes do Done; sleep 1; echo "the letter is $(of 'A third-party app was added')"

echo "== an invitation"
told invitation 'Plans for spring' 5-invitation; notes do Accept; sleep 1; echo "in front $(mouse front), the letter is $(of 'Plans for spring')"
python3 "$here/mail.py" wait 'Accepted: Plans for spring' Sent | head -3

echo "== an assistant on this Mac"
mkdir -p Claude.app/Contents/MacOS; swiftc -O "$here/claude.swift" -o Claude.app/Contents/MacOS/Claude; cp "$here/claude.plist" Claude.app/Contents/Info.plist
codesign --force --sign - Claude.app; /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$PWD/Claude.app"
"$lihua" agents >/dev/null; open "$app"; sleep 3; work
told friend 'Shall we walk or row?' 6-ask; notes over 'Shall we walk or row?'; shot 6-ask-over; notes do 'Reply with Claude'; sleep 3; shot 6-asked
echo "in front $(mouse front), it got: $(cat asked.txt 2>/dev/null)"; kill "$(pgrep -f Claude.app/Contents/MacOS/Claude)"

echo "== an answer of one's own"
told friend 'Which boat?' 7-reply; notes do Reply; sleep 2; echo "in front $(mouse front)"; keys 'keystroke "The green one."'; sleep 1; shot 7-replied; keys 'key code 53'

echo "== with no window of Lihua"
mouse close Lihua Lihua; sleep 1; told friend 'The last ferry' 8-closed; notes do Done; sleep 1.5; echo "in front $(mouse front), the letter is $(of 'The last ferry'), windows: $(mouse windows Lihua | grep -c 'shown true')"

echo "== with Lihua closed"
told friend 'Left on the quay' 9-quit; quit; work
mouse at "$(($(system_profiler SPDisplaysDataType | sed -n 's/.*Resolution: \([0-9]*\) x.*/\1/p' | head -1) - 40))" 12; sleep 2; shot 9-center; notes list >"$out/9-center.txt"
notes do Done; sleep 8; shot 9-after; echo "in front $(mouse front), the letter is $(of 'Left on the quay')"; pgrep -lf "$app/Contents/MacOS"

echo "== as Apple would have to allow it"
quit
cat >allowed.plist <<X
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>com.apple.developer.usernotifications.communication</key><true/></dict></plist>
X
/usr/libexec/PlistBuddy -c 'Add :NSUserActivityTypes array' -c 'Add :NSUserActivityTypes:0 string INSendMessageIntent' "$app/Contents/Info.plist"
sign --entitlements allowed.plist; open -g "$app"; sleep 8; pgrep -lf "$app/Contents/MacOS" || echo "macOS does not start it"
notes over Lihua; notes do Allow; sleep 1
told friend 'With a face of its own' 10-allowed; notes over 'With a face of its own'; shot 10-allowed-over
told machine 'A company all the same' 11-allowed-machine
/usr/bin/log show --last 6m --style compact --predicate 'process == "usernoted" OR process == "NotificationCenter" OR (process == "Lihua" AND subsystem == "com.apple.usernotifications")' 2>/dev/null | grep -i 'lihua' | grep -i -E 'error|denied|entitle|intent|communication' | tail -20 | cut -c1-400
cp ~/Library/Logs/DiagnosticReports/Lihua* "$out/" 2>/dev/null && echo "::error::it crashed"
find ~/Library/Application\ Support/io.github.songkeys.lihua -name 'app.log' -exec tail -20 {} +; tail -5 server.log
exit 0
