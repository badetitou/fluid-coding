#!/usr/bin/env bash
# Build and install the app into ~/Applications (or INSTALL_DIR). No sudo.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
bash "$ROOT/scripts/build-app.sh"

DEST="${INSTALL_DIR:-$HOME/Applications}"
mkdir -p "$DEST"
rm -rf "$DEST/fluid-coding.app"
cp -R "$ROOT/dist/fluid-coding.app" "$DEST/fluid-coding.app"

# Install a `fluid` terminal launcher so `fluid .` opens the current directory as a project.
# Prefer /usr/local/bin (already on PATH for most macOS users); fall back to ~/.local/bin.
BIN_DIR="${FLUID_BIN_DIR:-}"
if [[ -z "$BIN_DIR" ]]; then
  if [[ -d /usr/local/bin && -w /usr/local/bin ]]; then
    BIN_DIR=/usr/local/bin
  else
    BIN_DIR="$HOME/.local/bin"
  fi
fi
mkdir -p "$BIN_DIR"
LAUNCHER="$BIN_DIR/fluid"
APP_PATH="$DEST/fluid-coding.app"
if [[ -e "$LAUNCHER" ]]; then
  if ! grep -q 'fluid-coding terminal launcher' "$LAUNCHER"; then
    echo "install-local: refusing to overwrite $LAUNCHER (not a fluid-coding launcher)" >&2
    echo "Re-run with FLUID_BIN_DIR=<writable dir> to install the launcher elsewhere." >&2
    exit 1
  fi
fi
escaped=${APP_PATH//\\/\\\\}
escaped=${escaped//\"/\\\"}
escaped=${escaped//\$/\\\$}
escaped=${escaped//\`/\\\`}
cat > "$LAUNCHER" <<EOF
#!/usr/bin/env bash
# fluid-coding terminal launcher
set -euo pipefail
APP="$escaped"
BIN="\$APP/Contents/MacOS/fluid-coding"
if [[ ! -x "\$BIN" ]]; then
  echo "fluid: no app at \$APP (re-run scripts/install-local.sh)" >&2
  exit 1
fi
if [[ \$# -gt 0 && \${1:0:1} != - ]]; then
  DIR="\$1"
  shift
  if [[ ! -d "\$DIR" ]]; then
    echo "fluid: not a directory: \$DIR" >&2
    exit 1
  fi
  exec "\$BIN" --workspace "\$DIR" "\$@"
fi
exec "\$BIN" "\$@"
EOF
chmod +x "$LAUNCHER"

echo "install-local: installed $APP_PATH"
echo "install-local: installed $LAUNCHER (use: fluid . to open the current project)"
echo "Launch the app directly with: open \"$APP_PATH\""
case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *) echo "Add $BIN_DIR to your PATH to use 'fluid' in a new terminal:
  export PATH=\"$BIN_DIR:\$PATH\"" ;;
esac
echo "Terminal-only alternative: cargo install --path crates/fluid-cli --force && fluid-coding"
