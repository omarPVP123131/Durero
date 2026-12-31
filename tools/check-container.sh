#!/usr/bin/env bash
# ECO-05: build offline from pinned Durero sources and the SHA-verified checker asset.
set -euo pipefail
cd "$(dirname "$0")/.."
source tools/lib/target-dir.sh

CTX="$DURERO_TARGET_DIR/eco05-context"
IMAGE="${DURERO_CONTAINER_IMAGE:-durero:eco05}"

if ! command -v docker >/dev/null 2>&1; then
  echo "ECO-05: Docker/BuildKit es necesario para construir la imagen" >&2
  exit 1
fi

rm -rf "$CTX"
mkdir -p "$CTX/Durero" "$CTX/abada"
# Only tracked project inputs enter the Docker context; never include Cargo
# output, .git, secrets, or adjacent working copies.
tar_excludes=(--exclude='./.git' --exclude='./lcov.info')
if [[ -n "${DURERO_TARGET_RELATIVE:-}" ]]; then tar_excludes+=(--exclude="./$DURERO_TARGET_RELATIVE"); fi
tar "${tar_excludes[@]}" -cf - . | tar -xf - -C "$CTX/Durero"

python3 tools/install-abada.py --target x86_64-unknown-linux-gnu --dest "$CTX/abada"

echo "ECO-05: build Docker sin red; el asset Ábada ya se verificó por SHA-256"
DOCKER_BUILDKIT=1 docker build \
  --pull \
  --network=none \
  --platform=linux/amd64 \
  --file "$CTX/Durero/Dockerfile" \
  --tag "$IMAGE" \
  "$CTX"
docker run --rm "$IMAGE" --version
