#!/usr/bin/env python3
"""GOB-12: guard the beta readiness review and its evidence links."""
from pathlib import Path
import re
from urllib.parse import unquote, urlsplit

root = Path(__file__).resolve().parents[1]
review_path = root / "docs/BETA-READINESS.md"
review = review_path.read_text(encoding="utf-8")
required = (
    "# Revisión de preparación beta — decisión: NO APTO",
    "## Recomendación ejecutiva",
    "## Revisión de las fases 92–98",
    "## Evidencia de gates locales",
    "## Condiciones para cambiar la recomendación",
    "## Límite de autorización",
    "84.91 % de líneas",
    "qpdf",
    "`cargo doc --workspace --no-deps --locked`: **PASS**",
    "no crea\nun tag",
)
missing = [item for item in required if item not in review]
if missing:
    raise SystemExit(f"GOB-12: falta contenido obligatorio: {missing}")
for target in re.findall(r"\[[^]]+\]\(([^)]+)\)", review):
    parts = urlsplit(target)
    if parts.scheme or parts.netloc:
        continue
    destination = (review_path.parent / unquote(parts.path)).resolve()
    if not destination.exists():
        raise SystemExit(f"GOB-12: referencia local rota: {target}")
if "**NO APTO para promover o etiquetar `0.1.0`" not in review:
    raise SystemExit("GOB-12: la recomendación debe ser explícita")
print("GOB-12 readiness: recomendación, 7 fases, gates, condiciones y autorización verificados")
