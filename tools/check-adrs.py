#!/usr/bin/env python3
"""ING-23: validate ADR IDs, index, required fields, and local links."""
from __future__ import annotations

import re
from pathlib import Path
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
ADR_DIR = ROOT / "docs/adr"
INDEX = ADR_DIR / "README.md"
VALID_STATES = {"Propuesta", "Aceptada", "Rechazada", "Sustituida"}
REQUIRED_FIELDS = (
    "Fecha de registro", "Estado", "Contexto", "Decisión",
    "Alternativas consideradas", "Consecuencias", "Referencias",
)


def fail(message: str) -> None:
    raise SystemExit(f"ING-23 ADR: {message}")


def heading_anchors(text: str) -> set[str]:
    anchors: set[str] = set()
    counts: dict[str, int] = {}
    for heading in re.findall(r"(?m)^#{1,6}\s+(.+?)\s*#*\s*$", text):
        base = re.sub(r"[^\w\- ]", "", heading.lower(), flags=re.UNICODE).replace(" ", "-")
        count = counts.get(base, 0)
        counts[base] = count + 1
        anchors.add(base if count == 0 else f"{base}-{count}")
    return anchors


def check_links(path: Path, text: str) -> None:
    for target in re.findall(r"\[[^]]+\]\(([^)]+)\)", text):
        parts = urlsplit(target)
        if parts.scheme or parts.netloc or target.startswith("mailto:"):
            continue
        local_path = unquote(parts.path)
        destination = (path.parent / local_path).resolve() if local_path else path.resolve()
        if not destination.exists():
            fail(f"{path.relative_to(ROOT)}: referencia rota {target}")
        if parts.fragment and destination.is_file() and destination.suffix.lower() in {".md", ".markdown"}:
            anchors = heading_anchors(destination.read_text(encoding="utf-8"))
            if unquote(parts.fragment).lower() not in anchors:
                fail(f"{path.relative_to(ROOT)}: ancla inexistente {target}")


if not INDEX.is_file():
    fail("falta docs/adr/README.md")
index_text = INDEX.read_text(encoding="utf-8")
rows = re.findall(
    r"(?m)^\| \[(ADR-\d{4})\]\(([^)]+)\) \| (\d{4}-\d{2}-\d{2}) \| (Propuesta|Aceptada|Rechazada|Sustituida) \| .+ \|$",
    index_text,
)
if not rows:
    fail("el índice no tiene filas ADR válidas")
ids = [row[0] for row in rows]
if ids != sorted(ids) or len(ids) != len(set(ids)):
    fail("los IDs del índice deben ser únicos y ascendentes")

indexed_files: set[Path] = set()
for adr_id, link, index_date, index_state in rows:
    file_path = (ADR_DIR / link).resolve()
    if file_path.parent != ADR_DIR.resolve() or not file_path.is_file():
        fail(f"{adr_id}: archivo ausente o fuera de docs/adr/: {link}")
    if not file_path.name.startswith(f"{int(adr_id[-4:]):04d}-"):
        fail(f"{adr_id}: el nombre del archivo debe comenzar con el ID")
    text = file_path.read_text(encoding="utf-8")
    title = re.search(r"(?m)^# (ADR-\d{4}): (.+)$", text)
    if not title or title.group(1) != adr_id:
        fail(f"{file_path.name}: título e ID no coinciden")
    for field in REQUIRED_FIELDS:
        if not re.search(rf"(?m)^- \*\*{re.escape(field)}:\*\* .+", text):
            fail(f"{adr_id}: falta el campo {field}")
    date = re.search(r"(?m)^- \*\*Fecha de registro:\*\* (\d{4}-\d{2}-\d{2})$", text)
    state = re.search(r"(?m)^- \*\*Estado:\*\* (Propuesta|Aceptada|Rechazada|Sustituida)$", text)
    if not date or date.group(1) != index_date:
        fail(f"{adr_id}: fecha ISO ausente o distinta a la del índice")
    if not state or state.group(1) not in VALID_STATES or state.group(1) != index_state:
        fail(f"{adr_id}: estado ausente o distinto al del índice")
    check_links(file_path, text)
    indexed_files.add(file_path)

actual_files = {path.resolve() for path in ADR_DIR.glob("[0-9][0-9][0-9][0-9]-*.md")}
if actual_files != indexed_files:
    missing = sorted(path.name for path in actual_files - indexed_files)
    stale = sorted(str(path) for path in indexed_files - actual_files)
    fail(f"índice/archivos difieren; sin indexar={missing}, ausentes={stale}")
check_links(INDEX, index_text)
print(f"ING-23 ADR: {len(rows)} decisiones, IDs/fechas/estados/campos y enlaces verificados")
