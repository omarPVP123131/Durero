#!/usr/bin/env bash
set -euo pipefail

required_version=0.22.3
if ! command -v cargo-deny >/dev/null 2>&1; then
  echo "cargo-deny $required_version is required (install with: cargo install cargo-deny --locked --version $required_version)" >&2
  exit 127
fi
actual=$(cargo +stable deny --version)
if [[ "$actual" != *"$required_version"* ]]; then
  echo "expected cargo-deny $required_version, got: $actual" >&2
  exit 1
fi
cargo +stable deny check
