#!/usr/bin/env bash
# Fetches the two upstream projects, installs their Python parts and puts our apps into the SDK's workspace.
# Needs: git, uv, Rust (rustup). Run again after changing an app: it copies the apps afresh.
set -euo pipefail
cd "$(dirname "$0")/.."
export GIT_LFS_SKIP_SMUDGE=1
git submodule update --init
sdk=third_party/cmf-watch-sdk
for app in apps/*/; do
    name=$(basename "$app")
    rm -rf "$sdk/sdk/examples/$name"
    cp -r "$app" "$sdk/sdk/examples/$name"
    grep -q "\"examples/$name\"" "$sdk/sdk/Cargo.toml" || sed -i "0,/^members = \[/s||members = [\"examples/$name\", |" "$sdk/sdk/Cargo.toml"
done
if [ "${1:-}" != "--copy" ]; then
    (cd "$sdk" && uv sync --locked)
    (cd third_party/cmf-watch-utils && uv sync --locked)
fi
echo "ready: scripts/build.sh omnimatrix"
