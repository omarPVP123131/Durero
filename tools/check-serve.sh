#!/usr/bin/env bash
# HER-11: local HTTP preview, watch/rebuild and access-boundary integration test.
set -euo pipefail
cd "$(dirname "$0")/.."
BIN=target/debug/durero
cargo build --locked -p durero-cli
python3 tools/test-durero-serve.py "$BIN"
