#!/bin/sh
# Tests the app together with its engine: four files at a time, each with a mailbox of its own. "test.sh macos" tests what
# only a Mac can do.
cd "$(dirname "$0")/.."
if [ "$1" = macos ]; then
  LIHUA_DATA_DIR=$(mktemp -d) exec nsh test tests/macos/*.test.ts --target macos --headless
fi
ls -S tests/*.test.ts | xargs -P 4 -I{} sh -c 'LIHUA_DATA_DIR=$(mktemp -d) nsh test "$1"' sh {}
