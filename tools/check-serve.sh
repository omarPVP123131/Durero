#!/usr/bin/env bash
# HER-11: local HTTP preview, watch/rebuild and access-boundary integration test.
set -euo pipefail
cd "$(dirname "$0")/.."
source tools/lib/target-dir.sh
BIN=$DURERO_TARGET_DIR/debug/durero
cargo build --locked -p durero-cli
python3 tools/test-durero-serve.py "$BIN"
