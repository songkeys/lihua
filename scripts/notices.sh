#!/bin/sh
# Builds what an iPhone runs when a server has called it, and leaves it where nsh.json looks for it. To be run before
# `nsh package --target ios` or `--target ios-simulator`, with the same target.
set -e
cd "$(dirname "$0")/.."

case $1 in
  ios) target=aarch64-apple-ios folder=iphoneos platform=iPhoneOS ;;
  ios-simulator) target=aarch64-apple-ios-sim folder=iphonesimulator platform=iPhoneSimulator ;;
  *) echo "usage: scripts/notices.sh ios|ios-simulator" >&2; exit 2 ;;
esac

IPHONEOS_DEPLOYMENT_TARGET=16.4 cargo build --release --locked -p lihua-notices --target $target
appex=target/$folder/Notices.appex
rm -rf $appex
mkdir -p $appex
cp target/$target/release/Notices crates/lihua-notices/Info.plist $appex
plutil -insert CFBundleSupportedPlatforms -json "[\"$platform\"]" $appex/Info.plist
