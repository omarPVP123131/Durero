#!/usr/bin/env bash
# ============================================================================
# conformance.sh — el arnés de conformidad de Durero v1.0
#
#   ./conformance/conformance.sh [ruta-al-binario]
#
# Comprueba, sin dependencias externas (bash + el binario `durero`):
#
#   1. cada caso de `conformance/cases/valid/*.dur` COMPILA (código 0, HTML y PDF);
#   2. cada caso de `conformance/cases/error/*.dur` FALLA con EXACTAMENTE el
#      diagnóstico que declara su primera línea (`% espera: D0900` …), y
#      NO deja PDF;
#   3. los tres ejemplos canónicos de `examples/` compilan.
#
# Salida: una línea por caso y un resumen. Código 0 si todo conforma, 1 si no.
# ============================================================================
set -u

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(dirname "$HERE")"
cd "$ROOT"
source tools/lib/target-dir.sh
BIN="${1:-$DURERO_TARGET_DIR/debug/durero}"

if [ ! -x "$BIN" ]; then
    echo "arnes: no existe el binario $BIN (compila: cargo build -p durero-cli)" >&2
    exit 2
fi

WORK="$(mktemp -d "${TMPDIR:-/tmp}/durero-arnes.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

pass=0
fail=0

ok_case() {
    local f="$1"
    local name
    name="$(basename "$f")"
    local out="$WORK/ok-$name"
    mkdir -p "$out"
    if "$BIN" "$f" --out "$out" >"$WORK/ok-$name.log" 2>&1; then
        local stem="${name%.dur}"
        if [ -f "$out/$stem.html" ] && [ -f "$out/$stem.pdf" ]; then
            echo "  ok   $name"
            pass=$((pass + 1))
        else
            echo "  FALLA $name — compiló pero sin HTML/PDF"
            fail=$((fail + 1))
        fi
    else
        echo "  FALLA $name — no compila:"
        sed 's/^/        /' "$WORK/ok-$name.log" | tail -6
        fail=$((fail + 1))
    fi
}

err_case() {
    local f="$1"
    local name
    name="$(basename "$f")"
    local first
    first="$(head -1 "$f")"
    local espera
    espera="$(printf '%s' "$first" | sed -n 's/^% espera: *//p')"
    if [ -z "$espera" ]; then
        echo "  FALLA $name — sin línea '% espera: <código>'"
        fail=$((fail + 1))
        return
    fi
    local out="$WORK/err-$name"
    mkdir -p "$out"
    if "$BIN" "$f" --out "$out" >"$WORK/err-$name.log" 2>&1; then
        echo "  FALLA $name — debía fallar con [$espera] y compiló"
        fail=$((fail + 1))
        return
    fi
    local stem="${name%.dur}"
    if [ -f "$out/$stem.pdf" ]; then
        echo "  FALLA $name — falló pero dejó PDF"
        fail=$((fail + 1))
        return
    fi
    # cada token de `espera` (código o fragmento entre «») debe aparecer
    local tokens
    tokens="$(printf '%s' "$espera" | tr ' ' '\n' | sed 's/«//;s/»//' | sed '/^$/d')"
    local missing=""
    while IFS= read -r tok; do
        [ -z "$tok" ] && continue
        if ! grep -qF -- "$tok" "$WORK/err-$name.log"; then
            missing="$missing $tok"
        fi
    done <<EOF_TOK
$tokens
EOF_TOK
    if [ -z "$missing" ]; then
        echo "  ok   $name → [$espera]"
        pass=$((pass + 1))
    else
        echo "  FALLA $name — falta en el diagnóstico:$missing"
        sed 's/^/        /' "$WORK/err-$name.log" | tail -6
        fail=$((fail + 1))
    fi
}

echo "== casos que deben compilar (conformance/cases/valid)"
for f in "$HERE"/cases/valid/*.dur; do
    ok_case "$f"
done

echo "== casos que deben fallar con su diagnóstico (conformance/cases/error)"
for f in "$HERE"/cases/error/*.dur; do
    err_case "$f"
done

echo "== ejemplos canónicos (examples/)"
for f in "$ROOT"/examples/*.dur; do
    ok_case "$f"
done

echo
echo "arnes: $pass conformes, $fail fallos"
[ "$fail" -eq 0 ]
