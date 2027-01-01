#!/bin/bash
# Starts the installed app again while it runs: behind another window and minimized.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd); out=$PWD/seen; mkdir -p "$out"; json=/usr/lib/io.github.songkeys.lihua/nsh/app.json
sudo apt-get install -yq xterm >/dev/null 2>&1
cat >/tmp/once.sh <<Y
openbox >/dev/null 2>&1 &
sleep 1
tell() { echo "\$1 -> \$(pgrep -xc Lihua) running (\$(pgrep -x Lihua | tr '\n' ' ')), in front: \$(xdotool getactivewindow getwindowname 2>/dev/null), its windows: \$(xdotool search --onlyvisible --name '^Lihua' 2>/dev/null | wc -l)"; }
Lihua >/dev/null 2>&1 & sleep 8; tell started
Lihua >/dev/null 2>&1 & sleep 5; tell 'started again'
xterm & sleep 2; tell 'behind a terminal'
Lihua >/dev/null 2>&1 & sleep 5; tell 'started again'; import -window root "$out/once-\$1.png"
xdotool search --name '^Lihua' | while read w; do xdotool windowminimize \$w; done; sleep 2; tell minimized
Lihua >/dev/null 2>&1 & sleep 5; tell 'started again'
pkill -x Lihua; pkill -x xterm; sleep 1
Y
for once in false true; do
  echo "== singleInstance: $once"
  [ $once = true ] && { jq -c '.singleInstance = true' $json >/tmp/app.json; sudo cp /tmp/app.json $json; }
  cat $json; echo
  xvfb-run -a -s "-screen 0 1600x1000x24" dbus-run-session -- bash /tmp/once.sh $once 2>/dev/null
done
