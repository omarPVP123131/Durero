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
    "TrueType outlines",
    "firma y tablas corresponden a ese mismo formato TrueType con `glyf/loca`",
    "OpenType con firma `OTTO` y contornos CFF (`CFF `) o CFF2 no está soportado",
    "`OS/2.fsType`",
    "embedding restringido (`0x0002`)",
    "8 MiB",
    "64 KiB en UTF-8",
    "512 líneas físicas",
    "256 asignaciones únicas",
    "1–8 columnas",
    "symlinks cuyo destino canónico quede fuera de ella",
    "No hay red, evaluación, macro, plugin",
    "no deja PDF/HTML parciales",
    "Un default implícito de CLI no borra una personalización",
    "`palette.ink`, `palette.accent` y paleta declarada",
    "MediaBox y caja de composición",
    "regiones de maestro y compositor multipágina",
    "se rechaza antes de emitir ambos formatos",
)
for text in required:
    assert text in flat, f"RFC-0012: falta cláusula o ejemplo: {text}"

assert rfc.index("durt_version = 1") < rfc.index('extends = "article"')
assert "No se admiten `null`, objetos" in flat
print("RFC-0012: esquema .durt v1, ejemplo y rechazo estricto verificados")
