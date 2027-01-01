#!/bin/bash
# Sends answers in the middle of a word, with the Mac's own Pinyin, and in Korean, where the last syllable is always open.
# send.sh <Lihua.app>
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd); out=$PWD/seen; mkdir -p "$out"; T=${RUNNER_TEMP:-/tmp}
within() { perl -e 'alarm shift; exec @ARGV' "$@"; }
shot() { screencapture -x "$out/$1.png"; }
swiftc -O "$here/mouse.swift" -o "$T/mouse"; swiftc -O "$here/keys.swift" -o "$T/keys" || exit 1
mouse() { within 60 "$T/mouse" "$@"; }
k() { within 60 "$T/keys" "$@"; }
type() { k type "$1"; sleep "${2:-1.2}"; }
key() { k key "$@"; sleep 0.9; }
# An input method that is chosen by a program takes hold once another app was in front.
turn() {
  k source "$@"; sleep 2; within 20 open -a TextEdit; sleep 4; key n cmd; type nihao; shot "$at-textedit"; k field "nihao in TextEdit"; key return
  within 20 open -a "$app"; sleep 3; k source "${@: -1}"
}
# answer: begins an answer to the letter that is open in the inbox
answer() { key 1 cmd; sleep 1; key r cmd; sleep 1.5; }
# sent <name>: what lies in Done now, where the last answer is on top
sent() { sleep 1; shot "$1-a"; key 3 cmd; sleep 1.5; shot "$1-b"; }
app=$1
within 30 open "$app"; sleep 12
mouse press Lihua 'Try with Sample Emails' 60; sleep 6; at=a; shot a0

echo "== Pinyin"
turn com.apple.inputmethod.SCIM com.apple.inputmethod.SCIM.ITABC
answer; type nihao; key space; type haode; k field "haode"; mouse hit Lihua Send; sent b1-hit
answer; type nihao; key space; type haode; mouse press Lihua Send; sent b2-pressed
# The next one has a draft by an assistant, which would go instead.
key 1 cmd; key e cmd; sleep 1
answer; type nihao; key space; type haode; shot b3-open; key return cmd; sent b3-once
key 1 cmd; sleep 1; shot b3-again; key space; key return cmd; sent b3-chosen
key 1 cmd; key f cmd; type mao 2; shot b4-search; k field "mao in the search"; key space; sleep 1; shot b5-search; key escape; key escape; sleep 1

echo "== Korean"; at=k
turn com.apple.inputmethod.Korean com.apple.inputmethod.Korean.2SetKorean
answer; type dkssudgktpdy; k field "dkssudgktpdy"; shot k1-text; key return cmd; k field "and Cmd+Return"; sent k1-once
answer; type dkssudgktpdy; mouse hit Lihua Send; sent k2-hit
key n cmd; sleep 1.5; type xhd; shot k3-to; k field "xhd in To"; key tab; type dkssud; key return; shot k4-subject; k field "after the subject"; type dkssud; key return; type dkssud; shot k5-text; k field "two lines"
key escape; sleep 1; key escape; sleep 1
key f cmd; type dkssud 2; shot k6-search; k field "dkssud in the search"
echo "== done"
