#!/usr/bin/env bash
# Builds Little Kingdom if needed and starts it. Hold Esc for a moment to quit.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
cargo build --release
exec "${CARGO_TARGET_DIR:-target}/release/little_kingdom" "$@"
