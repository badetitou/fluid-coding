#!/usr/bin/env bash
# Build and install the app into ~/Applications (or INSTALL_DIR). No sudo.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
bash "$ROOT/scripts/build-app.sh"

DEST="${INSTALL_DIR:-$HOME/Applications}"
mkdir -p "$DEST"
rm -rf "$DEST/fluid-coding.app"
cp -R "$ROOT/dist/fluid-coding.app" "$DEST/fluid-coding.app"

echo "install-local: installed $DEST/fluid-coding.app"
echo "Launch it with: open \"$DEST/fluid-coding.app\""
echo "Terminal-only alternative: cargo install --path crates/fluid-cli --force && fluid-coding"
