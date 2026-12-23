#!/bin/sh
# Builds .nsh/out/Lihua.app with the lihua command inside. What it is called
# with goes to `nsh package`: --run opens the app, --sign signs it.
set -e
cd "$(dirname "$0")/.."

cargo build --release -p lihua-cli
mkdir -p bin
cp target/release/lihua bin/
nsh package --target macos "$@"
