#!/bin/bash
# feed.sh <archive of 0.1.0>: makes of what Package made a 0.1.0 that looks for new versions at this machine, and a 0.1.1
# that waits for it there. Leaves the first in now/, and the feed in feed/.
set -euo pipefail
archive=$1
name=$(basename "$archive"); kind=${name#Lihua-0.1.0-}
rm -rf now next feed old entry && mkdir -p now next feed old entry
nsh keygen try >/dev/null
unpack() { case $archive in *.zip) 7z x -bso0 -bsp0 "$archive" "-o$1" ;; *) tar -xzf "$archive" -C "$1" ;; esac; }
pack() { case $archive in *.zip) (cd "$1" && 7z a -bso0 -bsp0 "$2" Lihua) ;; *) tar -czf "$2" -C "$1" Lihua ;; esac; }
unpack now & unpack next & wait
ls now/Lihua
cat now/Lihua/nsh/assets/nsh-updater.json; echo
as() {
  local at=$1/Lihua/nsh
  jq -c --arg v "$2" '.version = $v | .singleInstance = true' "$at/app.json" >one.json && mv one.json "$at/app.json"
  jq -c --arg v "$2" --arg k "$(cat try.pub)" 'del(.github) | .version = $v | .url = "http://127.0.0.1:8765/latest.json" | .publicKey = $k' "$at/assets/nsh-updater.json" >one.json
  mv one.json "$at/assets/nsh-updater.json"
}
as now 0.1.0; as next 0.1.1
here=$(pwd); [ "${OSTYPE:-}" = msys ] && here=$(pwd -W)
pack now "$here/old/Lihua-0.1.0-$kind" & pack next "$here/feed/Lihua-0.1.1-$kind" & wait
jq --arg k "$(cat try.pub)" '.version = "0.1.1" | .updater = { url: "http://127.0.0.1:8765/latest.json", publicKey: $k }' nsh.json >entry/nsh.json
cp App.tsx entry/
nsh update-manifest "feed/Lihua-0.1.1-$kind" --previous "old/Lihua-0.1.0-$kind" --entry entry --out feed --base-url http://127.0.0.1:8765 --key try.secret
ls -la feed; cat feed/latest.json
