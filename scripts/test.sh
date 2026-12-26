#!/bin/sh
# Tests the app together with its engine: four files at a time, each with a mailbox of its own.
cd "$(dirname "$0")/.."
ls -S tests/*.test.ts | xargs -P 4 -I{} sh -c 'LIHUA_DATA_DIR=$(mktemp -d) nsh test "$1"' sh {}
