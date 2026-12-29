#!/bin/sh
# Tests the app together with its engine: four files at a time, each with a mailbox of its own. "test.sh macos" tests what
# only a Mac can do, one file after the other.
cd "$(dirname "$0")/.."
each='LIHUA_DATA_DIR=$(mktemp -d) nsh test "$@"'
if [ "$1" = macos ]; then
  ls tests/macos/*.test.ts | xargs -I{} sh -c "$each" sh {} --target macos --headless
else
  ls -S tests/*.test.ts | xargs -P 4 -I{} sh -c "$each" sh {}
fi
