#!/usr/bin/env bash
# GOB-07: guard the published language compatibility boundary.
set -euo pipefail
cd "$(dirname "$0")/.."
python3 - <<'PY'
from pathlib import Path

spec = Path("docs/SPEC.md").read_text(encoding="utf-8")
versioning = Path("docs/VERSIONING.md").read_text(encoding="utf-8")
rfc = Path("docs/RFC/README.md").read_text(encoding="utf-8")
checks = {
    "SPEC v1.1 heading": (spec, "## 13. Línea de congelación v1.1"),
    "v1.0 baseline preserved": (spec, "compatibilidad con\n`.dur` v1.0"),
    "keywords frozen": (spec, "14 palabras clave"),
    "citation extension identified": (spec, "RFC-0004"),
    "compatible additions require RFC": (spec, "solo**\n  tras una RFC aceptada"),
    "major break boundary": (spec, "una línea normativa nueva (v2.0)"),
    "versioning links current freeze": (versioning, "§13 define con precisión"),
    "RFC process matches freeze": (rfc, "línea vigente del lenguaje `.dur` es **v1.1**"),
}
missing = [name for name, (text, marker) in checks.items() if marker not in text]
if missing:
    raise SystemExit(f"GOB-07: freeze policy incomplete/inconsistent: {missing}")
print(f"freeze policy: {len(checks)} compatibility-boundary assertions verified")
PY
