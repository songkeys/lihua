#!/bin/bash
# copy.sh <folder with Lihua-sim.tar.gz and greenmail.jar>: whether "Copy Code" on an iPhone's notification really copies.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd); got=$(cd "$1" && pwd); out=$RUNNER_TEMP/out; mkdir -p "$out"; cd "$RUNNER_TEMP"
rm -f /tmp/copy-*
# The ports that Lihua offers by itself.
sudo "$JAVA_HOME_21_arm64/bin/java" -Dgreenmail.smtp.hostname=127.0.0.1 -Dgreenmail.smtp.port=465 -Dgreenmail.imap.hostname=127.0.0.1 -Dgreenmail.imap.port=993 \
  -Dgreenmail.auth.disabled -Dgreenmail.users.login=email -jar "$got/greenmail.jar" >greenmail.log 2>&1 &
tar -xzf "$got/Lihua-sim.tar.gz"
xcodebuild -version | head -1; xcrun simctl list runtimes | grep iOS
runtime=$(xcrun simctl list runtimes -j | python3 -c 'import json, sys; print([r["identifier"] for r in json.load(sys.stdin)["runtimes"] if r["isAvailable"] and any(d["identifier"].endswith(".iPhone-17") for d in r["supportedDeviceTypes"])][-1])')
phone=$(xcrun simctl create Trial "iPhone 17" "$runtime"); echo "$phone with $runtime"
(cp -R "$here/Copy.xcodeproj" "$here/Host" "$here/Copy" .
xcodebuild build-for-testing -project Copy.xcodeproj -scheme Copy -destination "generic/platform=iOS Simulator" -derivedDataPath build ARCHS=arm64 ONLY_ACTIVE_ARCH=NO >build.txt 2>&1 || tail -30 build.txt) &
build=$!
xcrun simctl boot "$phone"; xcrun simctl bootstatus "$phone" -b | tail -1; xcrun simctl install "$phone" Lihua.app; wait $build
printf 'nothing yet' | xcrun simctl pbcopy "$phone"; echo "before: $(xcrun simctl pbpaste "$phone")"
TEST_RUNNER_X=1 xcodebuild test-without-building -xctestrun "$(ls build/Build/Products/*.xctestrun)" -destination "id=$phone" >test.txt 2>&1 &
test=$!
awaited() { for _ in $(seq 1000); do [ -e "/tmp/copy-$1" ] && return; kill -0 $test 2>/dev/null || return 1; sleep 0.5; done; return 1; }
# A letter each time the test asks for one. Silent pushes do nothing here, so it asks within the 15 s for which Lihua goes on.
(while kill -0 $test 2>/dev/null; do if [ -e /tmp/copy-send ]; then rm /tmp/copy-send; n=$((${n:-0} + 1)); python3 "$here/post.py" code "Your sign-in code, number $n"; fi; sleep 0.3; done) &
awaited added && xcrun simctl io "$phone" screenshot "$out/added.png" >/dev/null 2>&1
for when in away ended; do
  awaited $when-open || break; xcrun simctl io "$phone" screenshot "$out/$when-open.png" >/dev/null 2>&1; printf "nothing yet" | xcrun simctl pbcopy "$phone"; touch /tmp/copy-$when-seen
  awaited $when-done || break; xcrun simctl io "$phone" screenshot "$out/$when-done.png" >/dev/null 2>&1; echo "$when: copied '$(xcrun simctl pbpaste "$phone")'"; touch /tmp/copy-$when-read
done
wait $test; echo "the test ended with $?"; grep -E "error|passed|failed" test.txt | cut -c1-600 | tail -12
xcrun simctl io "$phone" screenshot "$out/end.png" >/dev/null 2>&1; cp test.txt "$out/"
xcrun simctl spawn "$phone" log show --last 6m --style compact --info --predicate 'process == "pasted" OR (process == "Lihua" AND subsystem CONTAINS "asteboard")' 2>/dev/null | tail -60 | cut -c1-400 >"$out/pasted.txt"; tail -20 "$out/pasted.txt"
xcrun simctl spawn "$phone" log show --last 15m --style compact --info --predicate '(process == "Lihua" AND category == "Connections" AND (eventMessage CONTAINS "Adding" OR eventMessage CONTAINS "Setting badge" OR eventMessage CONTAINS "Removing")) OR (process == "Lihua" AND (eventMessage CONTAINS "UISceneDidEnterBackground" OR eventMessage CONTAINS "UISceneWillEnterForeground"))' 2>/dev/null | cut -c1-240 >"$out/told.txt"; tail -60 "$out/told.txt"
echo "--- when it was active, and when it asked"
xcrun simctl spawn "$phone" log show --last 20m --style compact --info --predicate '(process == "Lihua" AND (eventMessage CONTAINS "eactivation reason" OR eventMessage CONTAINS "equest notification" OR eventMessage CONTAINS "equesting authorization with" OR eventMessage CONTAINS "equested authorization")) OR (process == "SpringBoard" AND eventMessage CONTAINS "lihua" AND eventMessage CONTAINS "authorization prompt")' 2>/dev/null | cut -c1-210 >"$out/asked.txt"; head -90 "$out/asked.txt"
exit 0
