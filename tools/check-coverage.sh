#!/usr/bin/env bash
# ING-16: line coverage of Durero crates only (Ábada is a separately maintained dependency).
set -euo pipefail
cd "$(dirname "$0")/.."

if ! cargo llvm-cov --version >/dev/null 2>&1; then
  echo "coverage: instala cargo-llvm-cov y el componente llvm-tools-preview" >&2
  exit 2
fi

cargo llvm-cov --workspace --all-targets --no-clean \
  --ignore-filename-regex 'abada-src' \
  --fail-under-lines 80 \
  --lcov --output-path lcov.info
