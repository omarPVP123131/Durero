#!/usr/bin/env bash
# QA-04: each malformed .dur must fail with its declared diagnostic and no output.
set -euo pipefail
cd "$(dirname "$0")/.."
source tools/lib/target-dir.sh

BIN="${1:-$DURERO_TARGET_DIR/debug/durero}"
if [[ ! -x "$BIN" ]]; then
  cargo build --locked -p durero-cli
fi

shopt -s nullglob
fixtures=(qa/malformed/*.dur)
if (( ${#fixtures[@]} < 12 )); then
  echo "malformed corpus: expected at least 12 fixtures, found ${#fixtures[@]}" >&2
  exit 1
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
passed=0
for file in "${fixtures[@]}"; do
  expected=$(sed -n '1s/^% espera: *//p' "$file")
  if [[ -z "$expected" ]]; then
    echo "malformed corpus: missing '% espera:' header in $file" >&2
    exit 1
  fi

  name=$(basename "$file" .dur)
  out="$work/$name"
  mkdir -p "$out"
  set +e
  timeout 10s "$BIN" "$file" --out "$out" >"$work/$name.log" 2>&1
  status=$?
  set -e
  if (( status == 0 )); then
    echo "malformed corpus: unexpectedly accepted $file" >&2
    exit 1
  fi
  if (( status == 124 || status == 137 )); then
    echo "malformed corpus: timeout while checking $file" >&2
    exit 1
  fi
  if grep -Eiq 'panicked at|thread .* panicked' "$work/$name.log"; then
    echo "malformed corpus: panic in $file" >&2
    cat "$work/$name.log" >&2
    exit 1
  fi
  if find "$out" -type f \( -name '*.pdf' -o -name '*.html' \) -print -quit | grep -q .; then
    echo "malformed corpus: emitted output for rejected $file" >&2
    exit 1
  fi
  for token in $expected; do
    token=${token//«/}
    token=${token//»/}
    if ! grep -qF -- "$token" "$work/$name.log"; then
      echo "malformed corpus: $file expected '$token'" >&2
      cat "$work/$name.log" >&2
      exit 1
    fi
  done
  passed=$((passed + 1))
done

echo "malformed corpus: $passed/${#fixtures[@]} fixtures rejected with expected diagnostics; no panic or artifacts"
