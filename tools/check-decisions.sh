#!/usr/bin/env bash
# GOB-11: validate decision IDs, required fields, and local references.
set -euo pipefail
cd "$(dirname "$0")/.."
python3 - <<'PY'
import re
from pathlib import Path

path = Path("docs/DECISIONS.md")
text = path.read_text(encoding="utf-8")
entries = re.split(r"(?m)^## (D-\d{4}) — .+$", text)
ids = entries[1::2]
bodies = entries[2::2]
if len(ids) < 3:
    raise SystemExit("GOB-11: expected at least three architecture/governance decisions")
if len(ids) != len(set(ids)):
    raise SystemExit("GOB-11: duplicate decision ID")
if ids != sorted(ids):
    raise SystemExit("GOB-11: decision IDs must be in ascending order")
required = ("**Fecha de registro:**", "**Estado:**", "**Contexto:**", "**Decisión:**", "**Consecuencias:**", "**Referencia:**")
for decision_id, body in zip(ids, bodies):
    missing = [field for field in required if field not in body]
    if missing:
        raise SystemExit(f"GOB-11: {decision_id} missing fields {missing}")
    date = re.search(r"\*\*Fecha de registro:\*\* (\d{4}-\d{2}-\d{2})", body)
    if not date:
        raise SystemExit(f"GOB-11: {decision_id} missing ISO registration date")
    for target in re.findall(r"\]\(([^)]+)\)", body):
        if target.startswith(("https://", "http://", "mailto:")):
            continue
        local = (path.parent / target.split("#", 1)[0]).resolve()
        if not local.exists():
            raise SystemExit(f"GOB-11: {decision_id} broken reference {target}")
print(f"decision register: {len(ids)} unique decisions with dates, states, fields and valid links")
PY
