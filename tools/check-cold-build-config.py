#!/usr/bin/env python3
"""ING-18: guard the clean-build measurement and its release/deploy gates."""
from pathlib import Path
import re

root = Path(__file__).resolve().parents[1]
workflow = (root / ".github/workflows/ci.yml").read_text(encoding="utf-8")
script = (root / "tools/bench-cold-build.py").read_text(encoding="utf-8")
doc = (root / "docs/BUILD-PERFORMANCE.md").read_text(encoding="utf-8")


def job(name: str) -> str:
    match = re.search(rf"(?ms)^  {re.escape(name)}:\n(.*?)(?=^  [A-Za-z0-9_-]+:\n|\Z)", workflow)
    assert match, f"falta el job {name}"
    return match.group(1)


cold = job("cold-build")
assert "runs-on: ubuntu-latest" in cold
permissions = re.search(r"(?ms)^    permissions:\n((?:^      [^\n]+\n)+)", cold)
assert permissions and {line.strip() for line in permissions.group(1).splitlines()} == {"contents: read"}
assert "dtolnay/rust-toolchain@1.85.1" in cold
assert "bench-cold-build.py" in cold
assert "DURERO_COLD_BUILD_RUNNER: ubuntu-latest" in cold
assert "actions/upload-artifact@v4" in cold and "durero-cold-build-report" in cold
assert "actions/cache@" not in cold, "la medición no debe restaurar caché de Cargo"
assert 'COMMAND = ["cargo", "build", "--workspace", "--locked", "--offline"]' in script
assert "RUNS = 3" in script and "LIMIT_MS = 120_000" in script
assert '"CARGO_TARGET_DIR": str(target_dir)' in script
assert '"CARGO_HOME": str(cargo_home)' in script
assert '"CARGO_INCREMENTAL": "0"' in script
assert "statistics.median" in script and "max(values)" in script
assert "rustc" in script and "host" in script and "runner" in script
assert "120.000 ms" in doc and "mediana, máximo" in doc
smoke = job("target-dir-smoke")
assert "CARGO_TARGET_DIR: /tmp/durero-custom-target" in smoke
assert "runner.temp" not in smoke, "runner context is unavailable in job-level env"
assert "needs: [test, toolchain-matrix, cold-build, target-dir-smoke, cross-platform]" in job("publish-docs")
assert "needs: [test, toolchain-matrix, cold-build, target-dir-smoke, cross-platform]" in job("publish-release")
print("ING-18 cold build: 3 isolated offline builds, max<120s gate and deploy/release dependencies verified")
