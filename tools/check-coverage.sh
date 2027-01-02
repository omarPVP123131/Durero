#!/usr/bin/env bash
# ING-16: line coverage of the full Durero Rust workspace; Ábada is a runtime process.
set -euo pipefail
cd "$(dirname "$0")/.."

if ! cargo llvm-cov --version >/dev/null 2>&1; then
  echo "coverage: instala cargo-llvm-cov y el componente llvm-tools-preview" >&2
  exit 2
fi

# Reuse instrumented build artifacts, but never mix stale profiles from another
# checkout or a previous run into this workspace's coverage result.
cargo llvm-cov clean --profraw-only

cargo llvm-cov --workspace --all-targets --no-clean \
  --fail-under-lines 80 \
  --lcov --output-path lcov.info
