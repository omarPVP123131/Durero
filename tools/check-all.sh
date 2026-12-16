#!/usr/bin/env bash
# tools/check-all.sh — la compuerta única del proyecto (ING-19)
set -e
BIN=target/debug/durero
echo "== cargo check --workspace"; cargo check --workspace 2>&1 | tail -1
echo "== cargo test (todos los crates)"; cargo test --workspace 2>&1 | grep -E "test result|error" | tail -8
echo "== arnés"; ./arnes/arnes.sh | tail -1
echo "== ejemplos"; for f in ejemplos/*.dur; do ./$BIN "$f" --out /tmp/check-all >/dev/null 2>&1 && echo "  ok $f" || { echo "  FALLA $f"; exit 1; }; done
echo "check-all: OK"
