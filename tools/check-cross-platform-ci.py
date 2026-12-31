#!/usr/bin/env python3
"""Guard native CI against targets without a pinned official Ábada binary."""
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
assert "- os: windows-latest" in cross and "- os: macos-15" in cross
assert "macos-latest" not in cross
assert "tools/install-abada.py --target auto" in cross
assert "DURERO_ABADA_BIN=$ABADA_BIN" in cross
assert "timeout-minutes: 60" in cross
for required in (
    "cargo check --workspace --locked",
    "cargo test --workspace --locked",
    "cargo clippy --workspace --all-targets --locked -- -D warnings",
    "cargo fmt --package durero-doc",
    "cargo doc --workspace --no-deps --locked",
):
    assert required in cross, f"cross-platform job missing {required}"

lock = (root / "tools/abada-assets.lock.json").read_text(encoding="utf-8")
assert '"x86_64-pc-windows-msvc"' in lock
assert '"aarch64-apple-darwin"' in lock
assert '"x86_64-unknown-linux-gnu"' in lock
for job_name in ("publish-docs", "publish-release"):
    assert "cross-platform" in job(job_name), f"{job_name} must wait for cross-platform CI"
assert "check-cross-platform-ci.py" in (root / "tools/check-all.sh").read_text(encoding="utf-8")
print("cross-platform CI: Windows x86_64/macOS arm64 use verified official Ábada assets and all native gates")
