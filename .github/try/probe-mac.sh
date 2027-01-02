#!/bin/bash
# How a Mac shows one letter in several ways, without and with what Apple has to allow.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd); out=$RUNNER_TEMP/out; mkdir -p "$out"; cd "$RUNNER_TEMP"
python3 - <<'PY'
import plistlib, subprocess
loud = {"dndMirrored": False, "dndDisplaySleep": False, "dndDisplayLock": False, "facetimeCanBreakDND": False, "repeatedFacetimeCallsBreaksDND": False, "playSoundsForForwardedNotifications": True}
subprocess.run(["defaults", "write", "com.apple.ncprefs", "dnd_prefs", "-data", plistlib.dumps(loud, fmt=plistlib.FMT_BINARY).hex()], check=True)
PY
launchctl kickstart -k "gui/$(id -u)/com.apple.usernoted"
launchctl load -w /System/Library/LaunchAgents/com.apple.notificationcenterui.plist
swiftc -O "$here/notes.swift" -o notes & swiftc -O "$here/probe.swift" -o Probe & wait
sw_vers -productVersion; csrutil status
cat >allowed.plist <<X
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>com.apple.developer.usernotifications.communication</key><true/></dict></plist>
X
try() { # <name of the app> <ways>… ; signs as $signed says
  local app=$1.app; shift; mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"; cp Probe "$app/Contents/MacOS/Probe"
  sed "s/test.example.probe/test.example.${app%.app}/; s/<string>Probe<\/string>\(.*\)/<string>Probe<\/string>\1/" "$here/Info.plist" >"$app/Contents/Info.plist"
  cp /System/Library/CoreServices/CoreTypes.bundle/Contents/Resources/GenericApplicationIcon.icns "$app/Contents/Resources/AppIcon.icns"
  # shellcheck disable=SC2086
  codesign --force --sign - $signed "$app"; codesign -d --entitlements - "$app" 2>/dev/null | tail -3
  mkdir -p "$out/${app%.app}"
  OUT="$out/${app%.app}" open -n --env OUT="$out/${app%.app}" --stderr "$out/${app%.app}/said.txt" "$app" --args "$@"
  sleep 3; ./notes over "${app%.app}" || ./notes list | grep -v AXMenu | head; ./notes do Allow
  for _ in $(seq 1 60); do pgrep -f "$app/Contents/MacOS/Probe" >/dev/null || break; sleep 1; done
  cat "$out/${app%.app}/said.txt"
}
echo "== without"; signed=""; try plainly plain picture message group
echo "== with"; signed="--entitlements allowed.plist"; try allowed message again group group-again count donated group-donated
/usr/bin/log show --last 4m --style compact --info --debug --predicate 'process == "usernoted" AND (eventMessage CONTAINS "test.example" OR eventMessage CONTAINS "ntitle")' 2>/dev/null | grep -i "presenting\|changing content\|entitle" | cut -c1-500 | tail -40
ls ~/Library/Logs/DiagnosticReports | grep -i probe
exit 0
