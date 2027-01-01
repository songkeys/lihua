#!/bin/bash
# Writes Chinese with the Mac's own Pinyin, with keys as from a keyboard. ime.sh <Lihua.app>
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd); out=$PWD/seen; mkdir -p "$out"; T=${RUNNER_TEMP:-/tmp}
within() { perl -e 'alarm shift; exec @ARGV' "$@"; }
shot() { screencapture -x "$out/$1.png"; }
swiftc -O "$here/mouse.swift" -o "$T/mouse"; swiftc -O "$here/keys.swift" -o "$T/keys" || exit 1
mouse() { within 60 "$T/mouse" "$@"; }
k() { within 60 "$T/keys" "$@"; }
type() { k type "$1"; sleep "${2:-1.2}"; }
key() { k key "$@"; sleep 0.9; }
within 30 open "$1"; sleep 12
mouse press Lihua 'Try with Sample Emails' 60; sleep 6; shot a0
k source com.apple.inputmethod.SCIM com.apple.inputmethod.SCIM.ITABC; sleep 2
# An input method that is chosen by a program takes hold once another app was in front.
within 20 open -a TextEdit; sleep 4; key n cmd; type nihao; shot a1-textedit; k field "nihao in TextEdit"; key space; k field "and space"; type rob; k field "rob in TextEdit"; key return; k field "and Return"
within 20 open -a "$1"; sleep 3; k source com.apple.inputmethod.SCIM.ITABC; shot a2

echo "== a new letter"
key n cmd; sleep 1.5; type rob; shot b1-to; k field "rob in To"; key return; shot b2-to; k field "and Return"
key delete; key delete; key delete; type tom; shot b3-to; k field "tom in To"; key return; shot b4-to; key return; shot b5-to; k field "tom, Return and Return"
type to; key delete; key delete; shot b6-to; k field "to, taken back"; key delete; shot b7-to; k field "and Backspace once more"
type mei; key return; key return; key return; k field "after another Return"; type nihao; shot b8-subject; k field "nihao in the subject"; key space; key return; k field "and Return"
type woshixiaoming; shot c1-text; k field "woshixiaoming"; key delete; key delete; type ng; key space; shot c2-text; k field "chosen"
type ceshi; key escape; shot c3-escape; k field "ceshi and Escape"; type ceshi; key return; shot c4-return; k field "ceshi and Return"; type haode; key 2; shot c5-two; k field "haode and 2"
key escape; sleep 1; shot c6-closed

echo "== a search"
key f cmd; type github; shot d1-search; k field "github in the search"; key return; shot d2-search; k field "and Return"; key escape; key escape
key f cmd; type mao; shot d3-search; k field "mao"; key space; sleep 1; shot d4-search; k field "and space"; key escape; key escape; sleep 1

echo "== the palette"
key k cmd; sleep 1; type settings; shot e1-palette; k field "settings in the palette"; key return; shot e2-palette; k field "and Return"; key escape; sleep 1; shot e3
echo "== an answer in the letter"
key r cmd; sleep 1.5; type nihao; shot f1-answer; k field "nihao in an answer"; key space; key return cmd; sleep 1.5; shot f2-sent
echo "== done"
