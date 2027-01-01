#!/bin/sh
# get.sh <artifact> <pattern>: the package to try, into got/. Out of the run of Package that RUN names, or else out of the
# draft of the release.
set -e
mkdir -p got
if [ "$RUN" ]; then gh run download "$RUN" -n "$1" -D got; else gh release download v0.1.0 --pattern "$2" --dir got; fi
ls -la got
