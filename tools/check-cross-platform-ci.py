#!/usr/bin/env python3
"""Guard native Windows/macOS Rust CI and its publication gates."""
from pathlib import Path
import re

root = Path(__file__).resolve().parents[1]
workflow = (root / ".github/workflows/ci.yml").read_text(encoding="utf-8")


def job(name: str) -> str:
    match = re.search(rf"(?ms)^  {re.escape(name)}:\n(.*?)(?=^  [A-Za-z0-9_-]+:\n|\Z)", workflow)
    assert match, f"missing CI job {name}"
    return match.group(1)


cross = job("cross-platform")
assert "runs-on: ${{ matrix.os }}" in cross
assert re.search(r"(?m)^        os: \[windows-latest, macos-latest\]$", cross)
assert "timeout-minutes: 60" in cross
assert "git clone --depth 1 --branch v1.0.0-rc.1" in cross
assert "4a9d8e1757f57e8d306d6c9ecc8cb60f5c85f6e8" in cross
assert "cargo check --workspace --locked" in cross
assert "cargo test --workspace --locked" in cross
assert "cargo clippy --workspace --all-targets --locked -- -D warnings" in cross
assert "cargo fmt --package durero-doc" in cross
assert "cargo doc --workspace --no-deps --locked" in cross
for job_name in ("publish-docs", "publish-release"):
    assert "cross-platform" in job(job_name), f"{job_name} must wait for cross-platform CI"
assert "check-cross-platform-ci.py" in (root / "tools/check-all.sh").read_text(encoding="utf-8")
print("cross-platform CI: Windows/macOS native check, test, clippy, fmt, docs and publication gates verified")
