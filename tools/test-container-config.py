#!/usr/bin/env python3
"""Static ECO-05 gate: pinned toolchain/base and verified offline checker input."""
from pathlib import Path
import re

root = Path(__file__).resolve().parents[1]
dockerfile = (root / "Dockerfile").read_text()
build = (root / "tools/check-container.sh").read_text()
workflow = (root / ".github/workflows/ci.yml").read_text()
lock = (root / "tools/abada-assets.lock.json").read_text()

assert re.search(r"FROM rust:1\.85\.1-bookworm@sha256:[0-9a-f]{64} AS build", dockerfile)
assert re.search(r"FROM debian:bookworm-slim@sha256:[0-9a-f]{64} AS runtime", dockerfile)
assert "RUSTUP_TOOLCHAIN=1.85.1" in dockerfile
assert "cargo build --release --locked --offline -p durero-cli" in dockerfile
assert "CARGO_NET_OFFLINE=true" in dockerfile
assert "durero check templates/report/main.dur" in dockerfile
assert "COPY abada/abada_checker /usr/local/bin/abada_checker" in dockerfile
assert "COPY --from=build /usr/local/bin/abada_checker" in dockerfile
assert "abada-release.json" in dockerfile
assert "tools/install-abada.py --target x86_64-unknown-linux-gnu" in build
assert "--network=none" in build and "--platform=linux/amd64" in build
assert "git clone" not in build and "abada-src" not in build
assert '"tag": "v1.0.0-rc.1"' in lock and "sha256" in lock
assert "docker run --rm \"$IMAGE\" --version" in build
assert "bash tools/check-container.sh" in workflow
assert "4a9d8e1757f57e8d306d6c9ecc8cb60f5c85f6e8" not in workflow
print("ECO-05 container: pinned Rust/base, SHA-verified Ábada asset, offline build and smoke gate verified")
