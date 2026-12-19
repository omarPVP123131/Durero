#!/usr/bin/env bash
# DOC-06: execute the init/check/render path documented in QUICKSTART.md.
set -euo pipefail
cd "$(dirname "$0")/.."
source tools/lib/target-dir.sh
DOC=docs/QUICKSTART.md
for command in \
  './target/release/durero init mi-documento' \
  './target/release/durero check mi-documento/main.dur' \
  './target/release/durero mi-documento/main.dur --out mi-documento/out'; do
  grep -Fq "$command" "$DOC" || { echo "quickstart: falta el comando $command en $DOC" >&2; exit 1; }
done

BIN="$DURERO_TARGET_DIR/release/durero"
if [ ! -x "$BIN" ]; then
  cargo build --release --locked -p durero-cli
fi
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
"$BIN" init "$WORK/mi-documento"
"$BIN" check "$WORK/mi-documento/main.dur"
"$BIN" "$WORK/mi-documento/main.dur" --out "$WORK/mi-documento/out"
for artifact in main.pdf main.html; do
  [ -s "$WORK/mi-documento/out/$artifact" ] || { echo "quickstart: falta $artifact" >&2; exit 1; }
done
echo "quickstart: init → check → PDF/HTML verificado"
