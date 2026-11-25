#!/usr/bin/env bash
# Build a local macOS .app bundle. No network, no sudo.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "build-app: macOS is required (codesign and .icns bundle)" >&2
  exit 1
fi

ICON="assets/fluid-coding.icns"
if [[ ! -s "$ICON" ]]; then
  echo "build-app: missing $ICON" >&2
  exit 1
fi

VERSION="${FLUID_VERSION:-0.0.0}"
VERSION="${VERSION#v}"

# The embedded app always talks to the local Rust server; mock mode is only for `pnpm dev`.
VITE_API_MODE=server pnpm --filter @fluid-coding/web build

# Guard: a shipped bundle must never contain the mock-mode label (dead-code eliminated when the
# production bundle is forced to server mode). If it does, the mock branch leaked into the app.
if grep -l 'local demo' apps/web/dist/assets/*.js >/dev/null 2>&1; then
  echo "build-app: mock-mode code leaked into the production bundle (found 'local demo')" >&2
  exit 1
fi
cargo build --release -p fluid-cli

APP="$ROOT/dist/fluid-coding.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp target/release/fluid-coding "$APP/Contents/MacOS/fluid-coding"
chmod +x "$APP/Contents/MacOS/fluid-coding"
cp "$ICON" "$APP/Contents/Resources/fluid-coding.icns"

cat > "$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleExecutable</key><string>fluid-coding</string>
  <key>CFBundleIconFile</key><string>fluid-coding.icns</string>
  <key>CFBundleIdentifier</key><string>com.badetitou.fluid-coding</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleName</key><string>fluid-coding</string>
  <key>CFBundleDisplayName</key><string>fluid-coding</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>LSUIElement</key><false/>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# A cargo-built Mach-O is linker-signed ad hoc with no resource seal. Copying it into a .app
# leaves the bundle invalid on macOS ("app is damaged"). Re-sign the whole bundle so Info.plist
# and resources are sealed. A Developer ID can be supplied with FLUID_SIGN_IDENTITY; without it
# we use ad-hoc, which still needs quarantine removal for browser downloads (see README).
SIGN_ARGS=(--force --deep --identifier com.badetitou.fluid-coding)
if [[ -n "${FLUID_SIGN_IDENTITY:-}" ]]; then
  SIGN_ARGS+=(--options runtime --sign "$FLUID_SIGN_IDENTITY")
else
  SIGN_ARGS+=(--sign -)
fi
codesign "${SIGN_ARGS[@]}" "$APP"
codesign --verify --deep --strict "$APP"

echo "build-app: $APP"
