#!/bin/sh
# Builds what one installs on this system, with the lihua command inside, and leaves it in .nsh/out. What it is called with
# goes to `nsh package`: --run opens the app, --sign signs it, --arch universal makes it one for every Mac.
set -e
cd "$(dirname "$0")/.."

exe=
case $(uname) in
  Darwin) target=macos ;;
  Linux) target=linux ;;
  *) target=windows exe=.exe ;;
esac

mkdir -p bin
case " $* " in
  *" --arch universal "*)
    cargo build --release --locked -p lihua-cli --target aarch64-apple-darwin --target x86_64-apple-darwin
    lipo -create -output bin/lihua target/aarch64-apple-darwin/release/lihua target/x86_64-apple-darwin/release/lihua
    ;;
  *)
    cargo build --release --locked -p lihua-cli
    cp "target/release/lihua$exe" bin/
    ;;
esac
nsh package --target $target "$@"
