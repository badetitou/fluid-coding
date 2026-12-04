#!/usr/bin/env bash
# Rebuilds the checked-in reference WASM plugin:
#   fixtures/wasm/ref-analysis/build/wasm32-unknown-unknown/release/ref_analysis.wasm
# Needs the wasm32-unknown-unknown target: `rustup target add wasm32-unknown-unknown`.
# The file is tracked (added with `git add -f`, as `build/` is ignored), so a rebuild shows in `git diff`.
set -euo pipefail
cd "$(dirname "$0")/ref-analysis"
cargo build --release --locked --target wasm32-unknown-unknown
ls -l build/wasm32-unknown-unknown/release/ref_analysis.wasm
