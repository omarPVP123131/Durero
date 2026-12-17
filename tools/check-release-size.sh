#!/bin/sh
# ING-12: verifies the optimized, LTO-linked, stripped release binary is < 5 MB.
set -eu

cd "$(dirname "$0")/.."
cargo build --release --locked -p durero-cli

binary=target/release/durero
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
