#!/usr/bin/env bash
# REN-05: capture a measured LTO/strip release profile and its benchmark data.
set -euo pipefail
cd "$(dirname "$0")/.."
source tools/lib/target-dir.sh

cargo build --release --locked -p durero-cli
BENCHMARK_OUT="$DURERO_TARGET_DIR/benchmarks.csv" bash tools/benchmarks.sh
BIN="$DURERO_TARGET_DIR/release/durero"
bytes=$(wc -c < "$BIN" | tr -d '[:space:]')
rustc_version=$(rustc --version)
target_triple=$(rustc -vV | sed -n 's/^host: //p')
commit=$(git rev-parse --short HEAD)
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["workspace"]["package"]["version"])')
report="$DURERO_TARGET_DIR/release-benchmark.md"

{
  echo "# Release benchmark — Durero $version"
  echo
  echo "- Commit: $commit"
  echo "- Toolchain: $rustc_version ($target_triple)"
  echo "- Binary: $bytes bytes ($(awk -v n="$bytes" 'BEGIN { printf "%.2f", n/1000000 }') MB decimal)"
  echo "- Profile: LTO enabled, one codegen unit, stripped symbols (Cargo.toml)."
  echo "- Method: five runs per canonical example; median/min/max for parse, synth, verify, HTML, PDF and total."
  echo
  echo "Measurements (milliseconds):"
  echo
  echo '| Document | Phase | Rounds | Median | Min | Max |'
  echo '|---|---:|---:|---:|---:|---:|'
  python3 - <<'PY'
import csv
import os
with open(os.environ["DURERO_TARGET_DIR"] + "/benchmarks.csv", newline="", encoding="utf-8") as source:
    for row in csv.DictReader(source):
        print(f"| {row['document']} | {row['phase']} | {row['rounds']} | {row['median_ms']} | {row['min_ms']} | {row['max_ms']} |")
PY
} > "$report"

cat "$report"
