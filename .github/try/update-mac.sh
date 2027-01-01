#!/bin/bash
# update-mac.sh press|quit: installs the 0.1.0 of feed-mac.sh (got/old.zip) as a browser would leave it, lets it find the
# 0.1.1 of its feed (got/*), and changes over by the button, or by quitting and opening it again.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd); out=$PWD/seen; mkdir -p "$out"; T=${RUNNER_TEMP:-/tmp}; app=/Applications/Lihua.app
within() { perl -e 'alarm shift; exec @ARGV' "$@"; }
shot() { screencapture -x "$out/$1.png"; }
now() { perl -MTime::HiRes=time -e 'printf "%.1f\n", time'; }
since() { echo "$(now) - $1" | bc; }
pid() { pgrep -f "^$app/Contents/MacOS/Lihua" | head -1; }
is() { jq -r .version $app/Contents/Resources/nsh/app.json; }
swiftc -O "$here/mouse.swift" -o "$T/mouse" || exit 1
mouse() { within "$1" "$T/mouse" "${@:2}"; }
sw_vers -productVersion; uname -m; csrutil status
python3 -m http.server 8765 --bind 127.0.0.1 --directory got 2>"$out/served.txt" & server=$!

ditto -x -k got/old.zip /Applications
# As the Finder leaves it that has moved it there (0100). Without that macOS runs it from a place of its own where nobody
# can write, and Lihua only says that there is a newer one.
xattr -w com.apple.quarantine "0183;$(printf %x "$(date +%s)");Safari;$(uuidgen)" $app
spctl --assess --type execute -vv $app 2>&1 | head -3
open $app &
mouse 200 press com.apple.coreservices.uiagent Open 190 || echo "nobody asks"
mouse 130 press Lihua 'Try with Sample Emails' 120
echo "its mark: $(xattr -p com.apple.quarantine $app)"
# What macOS says to somebody else who changes a file of it.
touch $app/Contents/other 2>&1 | head -2; rm -f $app/Contents/other
sleep 1000 | $app/Contents/Resources/nsh/assets/bin/lihua mcp >/dev/null 2>&1 & assistant=$!
old=$(pid); inode=$(stat -f %i $app)
echo "$(is) runs as $old"
for _ in $(seq 90); do mouse 20 names Lihua >"$out/names.txt" 2>/dev/null; grep -q '0.1.1 is ready' "$out/names.txt" && break; sleep 1; done
grep -m1 '0.1.1' "$out/names.txt"; shot 1-ready; cat "$out/served.txt"
echo "beside it: $(ls -A /Applications | grep nsh-updater)"
began=$(now)
if [ "$1" = press ]; then
  mouse 30 press Lihua 'Settings, Lihua 0.1.1 is ready' 20; sleep 4; shot 2-settings
  began=$(now); mouse 30 press Lihua 'Restart to Update' 20
else
  osascript -e 'quit app "Lihua"' &
fi
for _ in $(seq 300); do kill -0 "$old" 2>/dev/null || break; sleep 0.1; done
echo "the old one was gone after $(since "$began") s, and on the disk is $(is)"
[ "$1" = press ] || { sleep 3; echo "running after the quit: $(pid)"; open $app; }
for _ in $(seq 300); do new=$(pid); [ -n "$new" ] && [ "$new" != "$old" ] && break; sleep 0.1; done
for _ in $(seq 60); do mouse 10 windows Lihua | grep -qE 'layer 0 shown (1|true) [0-9]{4}x' && break; sleep 0.3; done
echo "the new one runs as $new and had a window after $(since "$began") s"
sleep 6; shot 3-updated
mouse 30 press Lihua Settings 20; sleep 4; shot 4-version; mouse 30 names Lihua | grep -m3 'Lihua 0'
echo "the same folder as before: $([ "$inode" = "$(stat -f %i $app)" ] && echo yes || echo no); its mark: $(xattr -p com.apple.quarantine $app 2>&1)"
codesign --verify --deep --strict $app && echo "its signature holds"; spctl --assess --type execute -vv $app 2>&1 | head -3
xcrun stapler validate $app 2>&1 | tail -1
echo "the assistant's command still runs: $(kill -0 $assistant 2>/dev/null && echo yes || echo no)"
echo "put aside: $(ls -A /Applications | grep nsh-updater) $(find $app -name '*nsh-updater-*' | head)"
osascript -e 'quit app "Lihua"' & sleep 6; open $app; sleep 8; shot 5-again; echo "opened again it is $(is), runs as $(pid)"
cp ~/Library/Logs/DiagnosticReports/Lihua* "$out/" 2>/dev/null && echo "::error::it crashed"
find ~/Library/Application\ Support/io.github.songkeys.lihua -name '*.log' -not -name storage.log -exec tail -20 {} +
kill $server $assistant 2>/dev/null
exit 0
