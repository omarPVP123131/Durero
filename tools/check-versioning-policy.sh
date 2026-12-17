#!/usr/bin/env bash
# ING-24/GOB-06: check the canonical Cargo version and required policy stages.
set -euo pipefail
cd "$(dirname "$0")/.."

python3 - <<'PY'
import re
import tomllib
from pathlib import Path

with Path("Cargo.toml").open("rb") as cargo_file:
    manifest = tomllib.load(cargo_file)
version = manifest["workspace"]["package"]["version"]
if not re.fullmatch(r"0\.\d+\.\d+|[1-9]\d*\.\d+\.\d+", version):
    raise SystemExit(f"versioning: formato no SemVer: {version!r}")

policy = Path("docs/VERSIONING.md").read_text(encoding="utf-8")
required = [
    "0.0.x → 0.1.0",
    "0.1.x → 1.0.0",
    "1.x → 2.0.0",
    "tools/check-all.sh",
    "validación PDF",
    "CHANGELOG.md",
    "docs/SPEC.md",
    "docs/RFC/",
]
missing = [item for item in required if item not in policy]
if missing:
    raise SystemExit(f"versioning: faltan reglas en docs/VERSIONING.md: {missing}")

changelog = Path("CHANGELOG.md").read_text(encoding="utf-8")
if "docs/VERSIONING.md" not in changelog:
    raise SystemExit("versioning: CHANGELOG no enlaza la política canónica")
print(f"versioning: Cargo.toml {version}; política y changelog consistentes")
PY
