#!/usr/bin/env bash
# ECO-05: assemble a pinned offline build context, build the image and run it.
set -euo pipefail
cd "$(dirname "$0")/.."
source tools/lib/target-dir.sh

ABADA_COMMIT=4a9d8e1757f57e8d306d6c9ecc8cb60f5c85f6e8
ABADA_URL=https://github.com/omarPVP123131/Abada-Lang.git
CTX="$DURERO_TARGET_DIR/eco05-context"
ABADA_CHECKOUT="$DURERO_TARGET_DIR/eco05-abada-src"
IMAGE="${DURERO_CONTAINER_IMAGE:-durero:eco05}"

if ! command -v docker >/dev/null 2>&1; then
  echo "ECO-05: Docker/BuildKit es necesario para construir la imagen" >&2
  exit 1
fi

# Reuse the CI sibling checkout only when it is exactly the reviewed commit;
# otherwise fetch the pinned release tag and verify its immutable commit ID.
if [ -d ../abada-src/.git ] && [ "$(git -C ../abada-src rev-parse HEAD)" = "$ABADA_COMMIT" ]; then
  ABADA_REPO=../abada-src
else
  if [ ! -d "$ABADA_CHECKOUT/.git" ] || [ "$(git -C "$ABADA_CHECKOUT" rev-parse HEAD 2>/dev/null || true)" != "$ABADA_COMMIT" ]; then
    rm -rf "$ABADA_CHECKOUT"
    git clone --quiet --depth 1 --branch v1.0.0-rc.1 "$ABADA_URL" "$ABADA_CHECKOUT"
  fi
  actual=$(git -C "$ABADA_CHECKOUT" rev-parse HEAD)
  if [ "$actual" != "$ABADA_COMMIT" ]; then
    echo "ECO-05: Ábada no coincide con el commit fijado: $actual (esperado $ABADA_COMMIT)" >&2
    exit 1
  fi
  ABADA_REPO=$ABADA_CHECKOUT
fi

rm -rf "$CTX"
mkdir -p "$CTX/Durero" "$CTX/abada-src"
# Stage only tracked project inputs and the pinned dependency tree. Never pass
# the host target directory, .git, secrets, or unrelated sibling paths to Docker.
tar_excludes=(--exclude='./.git' --exclude='./lcov.info')
if [[ -n "${DURERO_TARGET_RELATIVE:-}" ]]; then tar_excludes+=(--exclude="./$DURERO_TARGET_RELATIVE"); fi
tar "${tar_excludes[@]}" -cf - . | tar -xf - -C "$CTX/Durero"
git -C "$ABADA_REPO" archive --format=tar "$ABADA_COMMIT" | tar -xf - -C "$CTX/abada-src"

DOCKER_BUILDKIT=1 docker build \
  --pull \
  --network=none \
  --platform=linux/amd64 \
  --file "$CTX/Durero/Dockerfile" \
  --tag "$IMAGE" \
  "$CTX"
docker run --rm "$IMAGE" --version
