#!/usr/bin/env bash
# Shared Cargo artifact path. Source this after entering the repository root.
# Convert relative overrides to absolute paths so subprocesses that cd elsewhere
# still use the same Cargo target directory.
_durero_helper_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DURERO_REPO_ROOT="$(cd "$_durero_helper_dir/../.." && pwd)"
_durero_target_input="${CARGO_TARGET_DIR:-target}"
case "$_durero_target_input" in
  /*) DURERO_TARGET_DIR="$_durero_target_input" ;;
  *) DURERO_TARGET_DIR="$DURERO_REPO_ROOT/$_durero_target_input" ;;
esac
CARGO_TARGET_DIR="$DURERO_TARGET_DIR"
DURERO_TARGET_RELATIVE=""
case "$DURERO_TARGET_DIR" in
  "$DURERO_REPO_ROOT"/*) DURERO_TARGET_RELATIVE="${DURERO_TARGET_DIR#"$DURERO_REPO_ROOT"/}" ;;
esac
export CARGO_TARGET_DIR DURERO_TARGET_DIR DURERO_REPO_ROOT DURERO_TARGET_RELATIVE
unset _durero_helper_dir _durero_target_input
