#!/usr/bin/env bash
# tools/bench-size.sh — REN-07: tamaño de los PDF de ejemplos y ahorro de Flate
#
# Compone cada ejemplo en un directorio temporal y muestra bytes totales y la
# línea `contenido:` de `durero pdfinfo` (contenido en claro → comprimido).
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
source tools/lib/target-dir.sh
BIN="$DURERO_TARGET_DIR/debug/durero"
OUT=$(mktemp -d /tmp/durero-bench-size.XXXXXX)
trap 'rm -rf "$OUT"' EXIT
total=0
for f in ejemplos/*.dur; do
    stem=$(basename "$f" .dur)
    mkdir -p "$OUT/$stem"
    if ! "$BIN" "$f" --out "$OUT/$stem" >/dev/null 2>&1; then echo "  (no compone) $f"; continue; fi
    sz=$(wc -c < "$OUT/$stem/$stem.pdf")
    total=$((total + sz))
    echo "$stem.pdf: $sz B"
    "$BIN" pdfinfo "$OUT/$stem/$stem.pdf" | grep '^contenido:' | sed 's/^/  /'
done
echo "total: $total B"
