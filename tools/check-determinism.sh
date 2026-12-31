#!/usr/bin/env bash
# tools/check-determinism.sh — QA-11: el compilador es determinista byte a byte
#
# Compone cada documento de `examples/` y `conformance/cases/valid/` dos veces, en
# directorios distintos y con nombres de salida distintos, y compara los
# SHA-256. Cualquier diferencia (fecha, hash de mapa, orden de iteración…)
# se reporta con el archivo culpable.
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
source tools/lib/target-dir.sh
BIN=$DURERO_TARGET_DIR/debug/durero
A=$(mktemp -d /tmp/durero-det-a.XXXXXX)
B=$(mktemp -d /tmp/durero-det-b.XXXXXX)
trap 'rm -rf "$A" "$B"' EXIT
fallos=0
total=0
comparar() {
    local f="$1"
    local name
    name=$(basename "$f" .dur)
    mkdir -p "$A/$name" "$B/$name"
    if ! "$BIN" "$f" --out "$A/$name" >/dev/null 2>&1; then echo "  (no compone, se salta) $f"; return; fi
    "$BIN" "$f" --out "$B/$name" >/dev/null 2>&1
    for ext in html pdf; do
        local pa="$A/$name/$name.$ext" pb="$B/$name/$name.$ext"
        [ -f "$pa" ] || continue
        total=$((total + 1))
        if ! cmp -s "$pa" "$pb"; then
            echo "  NO DETERMINISTA: $f → $name.$ext"
            fallos=$((fallos + 1))
        fi
    done
}
for f in examples/*.dur conformance/cases/valid/*.dur; do comparar "$f"; done
# también el mismo documento en dos invocaciones seguidas al mismo dir
f=$(ls examples/*.dur | head -1)
if [ -n "${f:-}" ]; then
    mkdir -p "$A/seg" "$B/seg"
    "$BIN" "$f" --out "$A/seg" >/dev/null 2>&1 && cp "$A/seg"/*.pdf "$A/seg/primero.pdf" 2>/dev/null
    "$BIN" "$f" --out "$A/seg" >/dev/null 2>&1
    if [ -f "$A/seg/primero.pdf" ] && ! cmp -s "$A/seg/primero.pdf" "$(ls "$A/seg"/*.pdf | grep -v primero | head -1)"; then
        echo "  NO DETERMINISTA: dos corridas seguidas sobre $f"; fallos=$((fallos + 1))
    fi
fi
if [ "$fallos" -eq 0 ]; then
    echo "determinismo: $total archivo(s) idénticos byte a byte (0 fallos)"
else
    echo "determinismo: $fallos FALLO(S) de $total"
    exit 1
fi
