#!/usr/bin/env python3
"""Build the stable JSON diagnostic catalog from docs/DIAGNOSTICS.md."""
from __future__ import annotations

import argparse
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "docs" / "DIAGNOSTICS.md"
OUTPUT = ROOT / "docs" / "diagnostics.json"
LOCK = ROOT / "tools" / "abada-diagnostics.lock.json"


def table_rows(text: str, heading: str) -> list[list[str]]:
    start = text.index(heading)
    end = text.find("\n## ", start + len(heading))
    section = text[start:] if end < 0 else text[start:end]
    rows = []
    for line in section.splitlines():
        if not line.startswith("|") or re.match(r"\|[-|: ]+\|$", line):
            continue
        cells = [cell.strip().strip("`") for cell in line.strip("|").split("|")]
        if cells and re.fullmatch(r"[DEW][0-9]{4}", cells[0]):
            rows.append(cells)
    return rows


def build() -> dict:
    reference = SOURCE.read_text(encoding="utf-8")
    lock = json.loads(LOCK.read_text(encoding="utf-8"))
    diagnostics = []

    for code, when, guidance in table_rows(reference, "## Durero — errores `D0xxx`"):
        diagnostics.append({
            "code": code,
            "origin": "durero",
            "severity": "error",
            "description": when,
            "guidance": guidance,
        })
    for code, when, effect in table_rows(reference, "## Durero — avisos `W0xxx`"):
        diagnostics.append({
            "code": code,
            "origin": "durero",
            "severity": "warning",
            "description": when,
            "guidance": effect,
        })
    for code, title, summary in table_rows(reference, "## Ábada — errores `E0xxx`"):
        diagnostics.append({
            "code": code,
            "origin": "abada",
            "severity": "error",
            "title": title,
            "description": summary,
            "guidance": "Consulta el código y el detalle del diagnóstico de Ábada.",
        })

    diagnostics.sort(key=lambda item: item["code"])
    codes = [item["code"] for item in diagnostics]
    if len(codes) != len(set(codes)):
        raise SystemExit("diagnostics: hay códigos duplicados en la referencia")
    expected_abada = set(lock["codes"])
    actual_abada = {item["code"] for item in diagnostics if item["origin"] == "abada"}
    if actual_abada != expected_abada:
        missing = sorted(expected_abada - actual_abada)
        extra = sorted(actual_abada - expected_abada)
        raise SystemExit(f"diagnostics: catálogo E desincronizado; faltan={missing}, sobran={extra}")

    return {
        "schema_version": 1,
        "catalog": "durero-diagnostics",
        "compatibility": "Durero 0.1.x",
        "abada": {"version": lock["tag"], "commit": lock["commit"]},
        "diagnostics": diagnostics,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="falla si el JSON generado está desactualizado")
    args = parser.parse_args()
    rendered = json.dumps(build(), ensure_ascii=False, indent=2) + "\n"
    if args.check:
        if not OUTPUT.is_file() or OUTPUT.read_text(encoding="utf-8") != rendered:
            raise SystemExit("diagnostics: docs/diagnostics.json está desactualizado; ejecuta tools/build-diagnostic-catalog.py")
        print("diagnostics: catálogo JSON está sincronizado")
    else:
        OUTPUT.write_text(rendered, encoding="utf-8")
        print(OUTPUT.relative_to(ROOT))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
