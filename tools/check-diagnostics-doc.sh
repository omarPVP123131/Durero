#!/usr/bin/env bash
# DOC-10: ensure the diagnostic reference covers Durero and the pinned Ábada protocol.
set -euo pipefail
cd "$(dirname "$0")/.."
python3 tools/build-diagnostic-catalog.py --check
python3 - <<'PY'
import json
import re
from pathlib import Path

reference = Path("docs/DIAGNOSTICS.md").read_text(encoding="utf-8")
documented = set(re.findall(r"^\| `([DEW][0-9]{4})` \|", reference, re.MULTILINE))
local_codes = set()
for source in Path("crates").rglob("*.rs"):
    local_codes.update(re.findall(r"\b[DW][0-9]{4}\b", source.read_text(encoding="utf-8")))

lock = json.loads(Path("tools/abada-diagnostics.lock.json").read_text(encoding="utf-8"))
if lock.get("tag") != "v1.0.0-rc.1" or lock.get("commit") != "4a9d8e1757f57e8d306d6c9ecc8cb60f5c85f6e8":
    raise SystemExit("diagnostics: catálogo Ábada no coincide con la versión aprobada en ADR-0004")
upstream_codes = set(lock.get("codes", []))
if not upstream_codes or any(not re.fullmatch(r"E[0-9]{4}", code) for code in upstream_codes):
    raise SystemExit("diagnostics: catálogo Ábada fijado está vacío o inválido")

missing = sorted((local_codes | upstream_codes) - documented)
if missing:
    raise SystemExit(f"diagnostics: faltan códigos en docs/DIAGNOSTICS.md: {', '.join(missing)}")
print(f"diagnostics: {len(local_codes)} códigos Durero y {len(upstream_codes)} códigos Ábada documentados ({lock['tag']})")
PY
