#!/usr/bin/env bash
# GOB-10: keep the release-note template aligned with changelog policy.
set -euo pipefail
cd "$(dirname "$0")/.."
python3 - <<'PY'
import re
from pathlib import Path

text = Path("docs/RELEASE_NOTES_TEMPLATE.md").read_text(encoding="utf-8")
required = [
    "## [vX.Y.Z]",
    "### Resumen",
    "### Añadido",
    "### Cambiado",
    "### Obsoleto",
    "### Eliminado",
    "### Corregido",
    "### Seguridad",
    "### Compatibilidad y migración",
    "### Validación",
]
missing = [heading for heading in required if heading not in text]
if missing:
    raise SystemExit(f"GOB-10: missing release-note sections: {missing}")
for marker in ("Cargo.toml", "CHANGELOG.md", "cargo test --workspace --locked", "tools/check-all.sh", "VERSIONING.md"):
    if marker not in text:
        raise SystemExit(f"GOB-10: missing release requirement {marker}")
if not re.search(r"vX\.Y\.Z.*AAAA-MM-DD", text):
    raise SystemExit("GOB-10: missing version/date placeholders")
print(f"release notes template: {len(required)} sections and release gates verified")
PY
