#!/usr/bin/env python3
"""Comprueba el contrato de diseño y la secuencia aprobada de Sprint 17."""
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RFC = ROOT / "docs/RFC/0014-sistema-de-diseno-durt.md"
PLAN = ROOT / "docs/SPRINT-17.md"

rfc = RFC.read_text(encoding="utf-8")
flat = " ".join(rfc.split())
plan = " ".join(PLAN.read_text(encoding="utf-8").split())

required = (
    "# RFC 0014 — `.durt` v2: sistema de diseño declarativo",
    "Estado: Aceptada",
    "durt_version = 2",
    "durt_version = 1",
    "PDF y HTML",
    "style.<component>.*",
    "placement.<component>.*",
    "token.*",
    "layout.<region>.*",
    "style.body.leading_ratio",
    "style.note.padding_pt",
    "layout.body.mode",
    "region.cover.role",
    "placement.title.region",
    "selector.unsafe-chart.label",
    "ornament.cover-bar.kind",
    "selector menos específico",
    "estilos nombrados reutilizables, herencia explícita de estilos y cascada",
    "### Componentes, estilos nombrados y selectores",
    "h1`, `h2`, `h3`, `h4`, `paragraph`, `list`, `quote`, `note`, `code",
    "ciclos",
    "256 KiB",
    "4.096 asignaciones únicas",
    "128 nodos de layout",
    "profundidad máxima 8",
    "32 MiB acumulados",
    "4–144 pt",
    "El texto Unicode se define por RFC-0015",
    "CSS, HTML, SVG, TeX, JavaScript, macros, expresiones, plugins",
    "no se ignoran ni cambian de significado silenciosamente",
    "ni se selecciona por número de línea",
    "mismo modelo validado",
    "qpdf --check",
    "mutool info",
    "RFC-0014 no afirma cobertura Unicode",
)
for clause in required:
    assert clause in flat, f"RFC-0014: falta cláusula: {clause}"

assert rfc.index("durt_version = 2") < rfc.index('extends = "magazine"')
assert "shaping unicode complejo" in flat.lower()
assert "plan de sprint 17 aprobado" in plan.lower()
assert "sprint 17 cubre `.durt` rico" in plan.lower()
assert "se difieren a un sprint 18" in plan.lower()
assert "| **135** |" in plan and "| **136** |" in plan
assert "| **139** |" in plan
print("RFC-0014: esquema declarativo v2, límites, paridad PDF/HTML y secuencia aprobada verificados")
