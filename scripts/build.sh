#!/usr/bin/env bash
# build.sh <app> [version]: tests an app on this computer, then builds its package for the watch.
set -euo pipefail
cd "$(dirname "$0")/.."
app=$1
scripts/setup.sh --copy >/dev/null
cd third_party/cmf-watch-sdk
host=$(rustc -vV | sed -n 's/^host: //p')
(cd sdk && cargo test --target "$host" -p "$app")
bash scripts/build-app "$app" "${2:-1}"
