#!/usr/bin/env python3
"""Static ECO-05 gate: all build inputs and the CI image smoke are pinned."""
from pathlib import Path
import re

root = Path(__file__).resolve().parents[1]
dockerfile = (root / "Dockerfile").read_text()
build = (root / "tools/check-container.sh").read_text()
workflow = (root / ".github/workflows/ci.yml").read_text()

assert re.search(r"FROM rust:1\.85\.1-bookworm@sha256:[0-9a-f]{64} AS build", dockerfile)
assert re.search(r"FROM debian:bookworm-slim@sha256:[0-9a-f]{64} AS runtime", dockerfile)
assert "RUSTUP_TOOLCHAIN=1.85.1" in dockerfile
assert "cargo build --release --locked --offline -p durero-cli" in dockerfile
assert "CARGO_NET_OFFLINE=true" in dockerfile
assert "durero check plantillas/informe/main.dur" in dockerfile
assert "USER 65532:65532" in dockerfile
assert "4a9d8e1757f57e8d306d6c9ecc8cb60f5c85f6e8" in build
assert "git -C \"$ABADA_REPO\" archive --format=tar \"$ABADA_COMMIT\"" in build
assert "--network=none" in build and "--platform=linux/amd64" in build
assert "docker run --rm \"$IMAGE\" --version" in build
assert "bash tools/check-container.sh" in workflow
assert "4a9d8e1757f57e8d306d6c9ecc8cb60f5c85f6e8" in workflow
print("ECO-05 container: toolchain, base digests, Ábada, build offline, example smoke y CI fijados")
