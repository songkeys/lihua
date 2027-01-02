#!/bin/bash
# lan-mac.sh <folder with Lihua.app.tar.gz and greenmail.jar>: what has macOS ask whether Lihua may find devices on local
# networks. It runs the trial of the notifications, and watches what the programs of Lihua turn to meanwhile.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd); out=$RUNNER_TEMP/net; mkdir -p "$out" "$RUNNER_TEMP/out"
echo "this machine: $(hostname)"; ifconfig en0 | grep inet; grep -v '^#' /etc/resolv.conf
swiftc -O "$here/asked.swift" -o "$RUNNER_TEMP/asked" && "$RUNNER_TEMP/asked" >"$out/asked.txt" &
sudo dtrace -s "$here/net.d" -o "$out/net.txt" 2>"$out/net.err" &
sudo tcpdump -i en0 -n -l -tttt -k NP 'udp or (tcp[tcpflags] & tcp-syn != 0)' >"$out/packets.txt" 2>"$out/packets.err" &
/usr/bin/log stream --info --debug --style compact --predicate '(process == "mDNSResponder" AND eventMessage CONTAINS "ihua") OR (process == "nehelper" AND eventMessage CONTAINS[c] "lihua") OR (process == "UserNotificationCenter") OR ((process == "Lihua" OR process == "lihua") AND subsystem BEGINSWITH "com.apple.network")' >"$out/log.txt" 2>/dev/null &
sleep 3
"$here/notices-mac.sh" "$1" >"$out/trial.txt" 2>&1
grep -E '^==|did |in front|sent|deal' "$out/trial.txt" | head -60
sudo pkill -INT -x dtrace; sudo pkill -INT -x tcpdump; sleep 3; sudo chmod a+r "$out"/*
echo "---- when macOS asked"; cat "$out/asked.txt"
echo "---- dtrace"; head -3 "$out/net.err"; tail -40 "$out/net.txt"
echo "---- what the programs of Lihua turned to"; grep -E '^[0-9]{4} ' "$out/net.txt" | awk '{print $5, $6, $7, $8, $9, $10}' | sort | uniq -c | sort -rn | head -60
echo "---- packets of Lihua"; grep -i 'lihua' "$out/packets.txt" | cut -c1-240 | head -60; tail -3 "$out/packets.err"
exit 0
