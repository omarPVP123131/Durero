#!/usr/bin/env sh
# ING-17: Rust API docs must build without warnings.
set -eu
cd "$(dirname "$0")/.."
RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps --locked
