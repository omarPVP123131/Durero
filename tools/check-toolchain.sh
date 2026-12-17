#!/usr/bin/env bash
set -euo pipefail

expected=1.85.1
actual=$(rustc --version)
if [[ "$actual" != "rustc $expected "* ]]; then
  echo "expected pinned rustc $expected, got: $actual" >&2
  exit 1
fi
printf 'toolchain: %s\n' "$actual"
