#!/usr/bin/env bash
# DOC-13: ensure contributor instructions cover current repository gates.
set -euo pipefail
cd "$(dirname "$0")/.."
python3 - <<'PY'
from pathlib import Path

doc = Path("CONTRIBUTING.md").read_text(encoding="utf-8")
workflow = Path(".github/workflows/ci.yml").read_text(encoding="utf-8")
checks = [
    "## Entorno",
    "## Compuertas antes de enviar",
    "## Cambios y pull requests",
    "## Lista de revisión",
    "cargo fmt --package durero-doc",
    "cargo clippy --workspace --all-targets --locked -- -D warnings",
    "cargo +stable install cargo-deny --locked --version 0.22.3",
    "cargo test --workspace --locked",
    "bash tools/check-all.sh",
    "bash tools/check-coverage.sh",
    "v1.0.0-rc.1",
    "un commit por fase",
]
missing = [value for value in checks if value not in doc]
if missing:
    raise SystemExit(f"DOC-13: missing contributor requirements: {missing}")
for gate in ("cargo clippy --workspace", "bash tools/check-deny.sh", "bash tools/check-all.sh"):
    if gate not in workflow:
        raise SystemExit(f"DOC-13: CI gate no longer matches contributor guide: {gate}")
print(f"contributing guide: {len(checks)} requirements and CI gate references verified")
PY
