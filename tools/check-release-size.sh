#!/usr/bin/env bash
# ING-12: verifies the optimized, LTO-linked, stripped release binary is < 5 MB.
set -eu

cd "$(dirname "$0")/.."
source tools/lib/target-dir.sh
cargo build --release --locked -p durero-cli

binary="$DURERO_TARGET_DIR/release/durero"
if [ ! -f "$binary" ]; then
    echo "release-size: no se encontró $binary" >&2
    exit 1
fi

bytes=$(wc -c < "$binary" | tr -d '[:space:]')
limit=5000000
if [ "$bytes" -ge "$limit" ]; then
    echo "release-size: $bytes bytes (límite estricto: < $limit)" >&2
    exit 1
fi

echo "release-size: $bytes bytes (< $limit); LTO y strip aplicados por Cargo.toml"
