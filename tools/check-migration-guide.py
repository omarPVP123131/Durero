#!/usr/bin/env python3
"""DOC-15: verify the migration guide stays tied to the audited baseline."""
from pathlib import Path
import re
import tomllib

root = Path(__file__).resolve().parents[1]
path = root / "docs/MIGRATION-0.1.md"
doc = path.read_text(encoding="utf-8")
normalized = " ".join(doc.split())
changelog = (root / "CHANGELOG.md").read_text(encoding="utf-8")
compat = (root / "docs/COMPATIBILITY.md").read_text(encoding="utf-8")
manifest = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
version = manifest["workspace"]["package"]["version"]

assert version == "0.1.0", f"la guía debe cotejarse con la release candidata: Cargo.toml es {version}"
assert "base `v0.0.10`" in normalized and "guía de migración para `v0.1.0`" in normalized
assert "## [v0.0.10]" in changelog and "No se requiere migración." in changelog
assert "## [v0.0.9]" in changelog and "No requiere migración." in changelog
assert "API Rust" in compat and "experimental" in compat
for required in (
    "VERSIONING.md", "COMPATIBILITY.md", "CHANGELOG.md", "QUICKSTART.md",
    "SPEC.md", "DIAGNOSTICS.md", "SPRINT-9.md",
):
    assert required in normalized, f"falta referencia de contrato: {required}"
for required in ("v0.0.10", "v0.0.9", "v0.0.8", "no hay una migración de fuente identificada", "no tiene una guía de migración de API garantizada", "no hay una migración", "--out salida"):
    assert required in normalized, f"falta límite o ejemplo de migración: {required}"

# Check every relative Markdown link, including heading fragments, in this guide.
def slug(heading: str) -> str:
    value = heading.strip().lower()
    value = re.sub(r"[`*_]", "", value)
    value = re.sub(r"[^\w\- ]", "", value, flags=re.UNICODE)
    return re.sub(r"\s+", "-", value)

headings = {slug(m.group(1)) for m in re.finditer(r"^#{1,6}\s+(.+?)\s*#*\s*$", doc, re.M)}
for label, target in re.findall(r"\[([^\]]+)\]\(([^)]+)\)", doc):
    if target.startswith(("https://", "http://", "mailto:")):
        continue
    file_part, sep, fragment = target.partition("#")
    resolved = (path.parent / file_part).resolve() if file_part else path
    assert resolved.is_file(), f"enlace local roto: [{label}]({target})"
    if sep and resolved == path.resolve():
        assert fragment in headings, f"fragmento local inexistente: [{label}]({target})"

source = re.findall(r"```dur\n(.*?)\n```", doc, re.S)
fixture = (root / "ejemplos/migracion-0.1-sin-cambios.dur").read_text(encoding="utf-8").rstrip()
assert source == [fixture], "el ejemplo .dur debe coincidir con el fixture verificado por check-all"
commands = re.findall(r"```sh\n(durero informe\.dur --out salida)\n```", doc)
assert len(commands) == 2 and commands[0] == commands[1], "ejemplo antes/después debe mostrar el comando sin cambios"
assert "refleja el alcance de `v0.1.0`" in normalized
print("DOC-15 migration guide: baseline, no-migration evidence, contract links and before/after example verified")
