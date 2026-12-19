#!/usr/bin/env bash
# ING-22: regression tests for custom Cargo artifact-directory resolution.
set -euo pipefail
cd "$(dirname "$0")/.."
root="$PWD"
helper="$root/tools/lib/target-dir.sh"

check_value() {
  local input="$1" expected="$2"
  CARGO_TARGET_DIR="$input" bash -c 'source "$1"; test "$CARGO_TARGET_DIR" = "$2"; test "$DURERO_TARGET_DIR" = "$2"; test -n "$DURERO_REPO_ROOT"' _ "$helper" "$expected"
}

check_value target "$root/target"
check_value 'tmp/dir with spaces' "$root/tmp/dir with spaces"
check_value /tmp/durero-custom-target /tmp/durero-custom-target

# The exported absolute path must survive a child changing its working directory.
CARGO_TARGET_DIR='tmp/dir with spaces' bash -c '
  source "$1"
  cd /tmp
  test "$CARGO_TARGET_DIR" = "$2"
  test "$DURERO_TARGET_DIR" = "$2"
' _ "$helper" "$root/tmp/dir with spaces"

echo "ING-22 CARGO_TARGET_DIR resolver: default, relative, absolute and spaced paths pass"
