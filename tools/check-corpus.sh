#!/usr/bin/env bash
# QA-12: run a 50-document regression corpus: arnés cases + generated variants.
set -euo pipefail
cd "$(dirname "$0")/.."
source tools/lib/target-dir.sh

BIN="${1:-$DURERO_TARGET_DIR/debug/durero}"
if [ ! -x "$BIN" ]; then
  cargo build --locked -p durero-cli
fi

count=$(find conformance/cases/valid conformance/cases/error qa/corpus -type f -name '*.dur' | wc -l | tr -d '[:space:]')
if [ "$count" -lt 50 ]; then
  echo "corpus: se requieren al menos 50 documentos; encontrados $count" >&2
  exit 1
fi

passed=0
log=$(mktemp)
trap 'rm -f "$log"' EXIT
for file in qa/corpus/*.dur; do
  if ! "$BIN" "$file" --check >/dev/null 2>"$log"; then
    echo "corpus: FALLA $file" >&2
    cat "$log" >&2
    exit 1
  fi
  passed=$((passed + 1))
done
if [ "$passed" -lt 25 ]; then
  echo "corpus: deben ejecutarse al menos 25 documentos nuevos; ejecutados $passed" >&2
  exit 1
fi

echo "corpus: $count documentos registrados; $passed fixtures nuevos verificados (--check)"
