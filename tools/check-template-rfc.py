#!/usr/bin/env python3
"""Verifica que RFC-0012 defina un contrato declarativo concreto y coherente."""
from pathlib import Path

root = Path(__file__).resolve().parents[1]
rfc = (root / "docs/RFC/0012-plantillas-personalizadas-pdf-html.md").read_text(encoding="utf-8")
flat = " ".join(rfc.split())

required = (
    "# RFC 0012 — Plantillas personalizadas para PDF y HTML",
    "`.durt` v1 usa registros de una línea `clave = valor`",
    "`durt_version = 1`",
    "claves desconocidas o repetidas son errores",
    'extends = "article"',
    "layout.body.columns = 2",
    'layout.flow = "continuous"',
    'font.body = "fonts/Body.ttf"',
)
for text in required:
    assert text in flat, f"RFC-0012: falta cláusula o ejemplo: {text}"

assert rfc.index("durt_version = 1") < rfc.index('extends = "article"')
assert "No se admiten `null`, objetos" in flat
print("RFC-0012: esquema .durt v1, ejemplo y rechazo estricto verificados")
