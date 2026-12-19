#!/usr/bin/env bash
# QA-15: validate emitted PDFs with independent qpdf and MuPDF parsers.
set -euo pipefail
cd "$(dirname "$0")/.."
source tools/lib/target-dir.sh

for tool in qpdf mutool; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "pdf-integrity: falta '$tool' (instala qpdf y mupdf-tools)" >&2
    exit 2
  fi
done

BIN="${1:-$DURERO_TARGET_DIR/debug/durero}"
if [ ! -x "$BIN" ]; then
  cargo build --locked -p durero-cli
fi
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

checked=0
for file in ejemplos/*.dur; do
  out="$WORK/$(basename "$file" .dur)"
  mkdir -p "$out"
  "$BIN" "$file" --out "$out" >/dev/null
  pdf="$out/$(basename "$file" .dur).pdf"
  [ -s "$pdf" ] || { echo "pdf-integrity: no se generó $pdf" >&2; exit 1; }
  qpdf --check "$pdf"
  mutool info "$pdf" >/dev/null
  checked=$((checked + 1))
done

[ "$checked" -gt 0 ] || { echo "pdf-integrity: no se validó ningún ejemplo" >&2; exit 1; }
echo "pdf-integrity: $checked PDF(s) aceptados por qpdf y mutool"
