#!/usr/bin/env bash
# FASE-139: build and independently validate the Unicode acceptance corpus.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
source tools/lib/target-dir.sh
BIN="${1:-$DURERO_TARGET_DIR/debug/durero}"
for tool in qpdf mutool; do
  command -v "$tool" >/dev/null 2>&1 || {
    echo "unicode-matrix: falta '$tool' (instala qpdf y mupdf-tools)" >&2
    exit 2
  }
done
if [ ! -x "$BIN" ]; then
  cargo build --locked -p durero-cli
fi
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
SOURCE="$ROOT/showcase/portix-os/unicode-matrix.dur"
TEMPLATE="$ROOT/showcase/portix-os/unicode-matrix.durt"
for n in 1 2; do
  mkdir -p "$WORK/run$n"
  "$BIN" "$SOURCE" --template-file "$TEMPLATE" --out "$WORK/run$n" >/dev/null
  PDF="$WORK/run$n/unicode-matrix.pdf"
  [ -s "$PDF" ] || { echo "unicode-matrix: PDF ausente" >&2; exit 1; }
  qpdf --check "$PDF" >/dev/null
  mutool info "$PDF" >/dev/null
  "$BIN" pdfinfo "$PDF" | grep -q 'páginas: 1'
done
mutool draw -q -F txt -o "$WORK/extracted.txt" "$WORK/run1/unicode-matrix.pdf"
python3 - "$WORK/extracted.txt" <<'PY'
from pathlib import Path
import sys
text = Path(sys.argv[1]).read_text(encoding="utf-8")
compact = "".join(text.split())
expected = [
    "ĀāČčŁłŐőŘřŽž",
    "Ελληνικά",
    "Καλημέρα,κόσμε.",
    "Кириллица",
    "Привет,мир.",
    "日本語の見本",
    "東京・大阪。",
]
missing = [sample for sample in expected if sample not in compact]
if missing:
    raise SystemExit(f"unicode-matrix: extractor omitted codepoints: {missing!r}\n{text}")
print("unicode-matrix: Latin Extended, Greek, Cyrillic and CJK codepoints extracted")
PY
cmp "$WORK/run1/unicode-matrix.pdf" "$WORK/run2/unicode-matrix.pdf"
echo "unicode-matrix: one-page PDF, qpdf, mutool, pdfinfo, Unicode extraction and deterministic repeat OK"
