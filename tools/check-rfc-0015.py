#!/usr/bin/env python3
"""Verifica el contrato Unicode base y la frontera de shaping de Sprint 17."""
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RFC = ROOT / "docs/RFC/0015-texto-unicode-pdf-base.md"
PLAN = ROOT / "docs/SPRINT-17.md"

rfc = RFC.read_text(encoding="utf-8")
flat = " ".join(rfc.split())
plan = " ".join(PLAN.read_text(encoding="utf-8").split())

required = (
    "# RFC 0015 — Texto Unicode y fuentes PDF base",
    "Estado: Aceptada",
    "`/CIDToGIDMap`",
    "`/ToUnicode` UTF-16BE",
    "`/Encoding /Identity-H`",
    "D0902",
    "D0903",
    "Latin Extended",
    "griego",
    "cirílico",
    "CJK horizontal",
    "silenciosamente por `?`; el comportamiento exacto se fija abajo",
    "D0903",
    "No normalizar ni transliterar",
    "font.<role>.fallback",
    "65.535 CIDs",
    "CID→GID",
    "surrogate",
    "shaping completo se evalúa separadamente para Sprint 18",
    "No se añade dependencia externa en FASE-137",
    "Arabic RTL, devanagari conjunct",
    "U+1F642",
    "qpdf",
    "MuPDF",
)
for clause in required:
    assert clause in flat, f"RFC-0015: falta cláusula: {clause}"

assert "sprint 17 cubre mapeo/visualización" in plan.lower()
assert "se difieren a un sprint 18" in plan.lower()
assert "| **136** |" in plan and "| **137** |" in plan
assert "| 136 |" in " ".join((ROOT / "docs/SPRINTS.md").read_text(encoding="utf-8").split())
print("RFC-0015: Unicode PDF base, fallback, diagnósticos y límite de shaping verificados")
