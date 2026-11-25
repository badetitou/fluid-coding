#!/usr/bin/env bash
# Build a local macOS .app bundle. No network, no sudo.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

ICON="assets/fluid-coding.icns"
if [[ ! -s "$ICON" ]]; then
  echo "build-app: missing $ICON" >&2
  exit 1
fi

VERSION="${FLUID_VERSION:-0.0.0}"
VERSION="${VERSION#v}"

pnpm --filter @fluid-coding/web build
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

echo "build-app: $APP"
