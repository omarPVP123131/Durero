#!/usr/bin/env bash
# DOC-10: ensure diagnostics reference all codes in Durero and pinned Ábada.
set -euo pipefail
cd "$(dirname "$0")/.."
python3 - <<'PY'
import re
import subprocess
from pathlib import Path

provider = Path("../abada-src")
if not provider.is_dir():
    raise SystemExit("diagnostics: falta ../abada-src; clona Abada-Lang v1.0.0-rc.1")
tag = subprocess.check_output(
    ["git", "-C", str(provider), "describe", "--tags", "--exact-match"], text=True
).strip()
if tag != "v1.0.0-rc.1":
    raise SystemExit(f"diagnostics: se esperaba Ábada v1.0.0-rc.1; checkout actual: {tag}")

reference = Path("docs/DIAGNOSTICS.md").read_text(encoding="utf-8")
documented = set(re.findall(r"^\| `([DEW][0-9]{4})` \|", reference, re.MULTILINE))
# D/W codes are owned by Durero; include tests so new diagnostics cannot evade the table.
local_codes = set()
for source in Path("crates").rglob("*.rs"):
    local_codes.update(re.findall(r"\b[DW][0-9]{4}\b", source.read_text(encoding="utf-8")))

# Read the canonical enum only (rather than comments/examples elsewhere in Ábada).
diag = (provider / "checker/crates/abada-domain/src/diag.rs").read_text(encoding="utf-8")
enum = diag.split("pub enum DiagCode {", 1)[1].split("\n}", 1)[0]
upstream_codes = set(re.findall(r"^[ \t]*(E[0-9]{4}),", enum, re.MULTILINE))
# Runtime-only codes are included by DiagCode::catalog() but not the enum.
upstream_codes.update({"E0702", "E0710"})

required = local_codes | upstream_codes
missing = sorted(required - documented)
if missing:
    raise SystemExit(f"diagnostics: faltan códigos en docs/DIAGNOSTICS.md: {', '.join(missing)}")
print(f"diagnostics: {len(local_codes)} códigos Durero y {len(upstream_codes)} códigos Ábada documentados ({tag})")
PY
