#!/bin/bash
# Runs the 0.1.0 of feed.sh until it has 0.1.1, restarts it with its button, and looks what is there then.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd); out=$PWD/seen; mkdir -p "$out"; app=$PWD/now/Lihua
python3 -m http.server 8765 --bind 127.0.0.1 --directory feed 2>"$out/served.txt" & server=$!
sleep 1000 | "$app/nsh/assets/bin/lihua" mcp >/dev/null 2>&1 & assistant=$!
cat >/tmp/update.sh <<X
openbox >/dev/null 2>&1 &
gsettings set org.gnome.desktop.interface toolkit-accessibility true 2>/dev/null
ui() { python3 "$here/ui.py" "\$@"; }
sleep 1
"$app/Lihua" >"$out/update.log" 2>&1 &
run=\$!
ui press 'Try with Sample Emails'
ui wait 'Settings, Lihua 0.1.1 is ready' 90
import -window root "$out/6-update.png"; ui names >"$out/6-update.txt"
ui press 'Settings, Lihua 0.1.1 is ready'; sleep 4; import -window root "$out/7-restart.png"
began=\$(date +%s.%N)
ui press 'Restart to Update'
for _ in \$(seq 300); do kill -0 \$run 2>/dev/null || break; sleep 0.2; done
echo "the old one was gone after \$(echo "\$(date +%s.%N) - \$began" | bc) s"
ui wait 'Settings' 30 && echo "the new one was there after \$(echo "\$(date +%s.%N) - \$began" | bc) s"
sleep 4; import -window root "$out/8-updated.png"
ui press 'Settings'; sleep 3; import -window root "$out/9-version.png"; ui names | grep 'Lihua 0'
echo "on the disk it is \$(jq -r .version "$app/nsh/app.json")"
echo "put aside: \$(find "$app" "$app/.." -maxdepth 4 -name '*nsh-updater-*' | tr '\n' ' ')"
new=\$(pgrep -x Lihua); echo "it runs as \$new, before it was \$run"; kill \$new
X
xvfb-run -a -s "-screen 0 1600x1000x24" dbus-run-session -- bash /tmp/update.sh
cat "$out/served.txt"; tail -20 "$out/update.log"
kill $server $assistant 2>/dev/null
