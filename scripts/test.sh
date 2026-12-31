#!/bin/sh
# Tests the app together with its engine: four files at a time, each with a mailbox of its own. "test.sh macos", "test.sh
# linux" and "test.sh windows" test what only a real window shows, on a computer of that kind, one file after the other.
cd "$(dirname "$0")/.."
each='LIHUA_DATA_DIR=$(mktemp -d) nsh test "$@"'
if [ "$1" ]; then
  ls tests/screen/*.test.ts | xargs -I{} sh -c "$each" sh {} --target "$1" --headless
else
  ls -S tests/*.test.ts | xargs -P 4 -I{} sh -c "$each" sh {}
fi
