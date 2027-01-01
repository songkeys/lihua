#!/bin/bash
# The first opening on macOS 26 with an Intel processor as somebody has it who uses only the mouse: nobody asks the app
# for its menus, which there waits for a service of the system that does not answer. At the end somebody does ask.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd); out=$RUNNER_TEMP/out; mkdir -p "$out"
within() { perl -e 'alarm shift; exec @ARGV' "$@"; }
mouse() { within "$1" "$RUNNER_TEMP/mouse" "${@:2}"; }
now() { date +%s; }
look() { echo "$(($(now) - began)) s: $(ps -o pid=,stat=,time=,rss= -p "$(pgrep -f '^/Applications/Lihua.app/Contents/MacOS/Lihua' || echo 99999)") / $(mouse 10 windows Lihua | grep -v x30 | tr '\n' ';')"; }
swiftc -O "$here/mouse.swift" -o "$RUNNER_TEMP/mouse" 2>/dev/null
xattr -w com.apple.quarantine "0083;$(printf %x "$(now)");Safari;$(uuidgen)" ~/Downloads/Lihua.dmg
open ~/Downloads/Lihua.dmg
for _ in $(seq 60); do [ -d /Volumes/Lihua/Lihua.app ] && break; sleep 1; done
sleep 8; mouse 60 drag Finder Lihua Applications
for _ in $(seq 60); do diff -rq /Volumes/Lihua/Lihua.app /Applications/Lihua.app >/dev/null 2>&1 && break; sleep 1; done
xattr -p com.apple.quarantine /Applications/Lihua.app; uptime
asked=$(now); open /Applications/Lihua.app &
mouse 200 click CoreServicesUIAgent 189 230 190; began=$(now); echo "the question came after $((began - asked)) s"
for _ in $(seq 60); do mouse 10 windows Lihua | grep -qE 'layer 0 shown (1|true) [0-9]{4}x' && { echo "WINDOW after $(($(now) - began)) s"; break; }; sleep 1; done
look; sleep 10; look; screencapture -x "$out/opened.png"; uptime
echo "now somebody asks for its menus"
mouse 25 press Lihua 'Try with Sample Emails' 20
look; pid=$(pgrep -f '^/Applications/Lihua.app/Contents/MacOS/Lihua')
within 60 sample "$pid" 2 -file "$out/sample.txt" >/dev/null 2>&1; grep -oE '(_prepareRecentItems|ISIconManager _init|WAITING_FOR_A_SYNCHRONOUS_REPLY)' "$out/sample.txt" | sort | uniq -c
screencapture -x "$out/asked.png"
exit 0
