#!/usr/bin/env python3
"""puente.py — el puente Ábada → Typst.

1. Verifica el módulo .aba con abada_checker (si falla, NO hay documento).
2. Ejecuta cada función exportada lista para valores y captura su render exacto.
3. Inyecta los literales verificados en la plantilla .typ.
4. Compila con typst → PDF.

La regla del puente: Typst NUNCA calcula; solo compone los literales que
Ábada ya verificó. Si un número cambia en el .aba, el PDF se regenera.
"""
import re
import subprocess
import sys
from pathlib import Path

ABADA = "/home/user/abada-src/checker/target/release/abada_checker"
TYPST = "/tmp/typst-x86_64-unknown-linux-musl/typst"


def main() -> int:
    here = Path(__file__).resolve().parent
    aba = here / "informe.aba"
    typ = here / "informe.typ"
    pdf = here / "informe.pdf"
    template = (here / "plantilla.typ").read_text()

    # 1) verificar: si Ábada rechaza, no hay documento
    v = subprocess.run([ABADA, str(aba)], capture_output=True, text=True)
    print(v.stdout.strip().splitlines()[0] if v.stdout else v.stderr.strip())
    if v.returncode != 0:
        print(v.stdout)
        print("El documento NO se emite: Ábada rechazó los números.")
        return 1

    # 2) valores verificados (el render exacto del oráculo de Ábada)
    valores = {}
    for fn in ["densidad_1", "masa_total", "masa_media"]:
        r = subprocess.run([ABADA, "--exec", str(aba), fn, ""], capture_output=True, text=True)
        if r.returncode != 0:
            print(f"evaluación de {fn} falló: {r.stderr.strip()}")
            return 1
        valores[fn] = r.stdout.strip()
    # las const de entrada también son valores que el compilador aprobó
    for c in re.finditer(r"const\s+(\w+)\s*:\s*\w+\s*=\s*(-?[\d_.]+)\s*;", aba.read_text()):
        valores.setdefault(c.group(1), c.group(2).replace("_", ""))
    print("valores verificados por Ábada:", valores)

    # 3) inyectar: reemplazo de marcadores {{fn}} por el literal verificado
    out = template
    for fn, val in valores.items():
        out = out.replace("{{" + fn + "}}", val)
    left = re.findall(r"\{\{\w+\}\}", out)
    if left:
        print("marcadores sin resolver:", left)
        return 1
    typ.write_text(out)

    # 4) componer con Typst
    c = subprocess.run([TYPST, "compile", str(typ), str(pdf)], capture_output=True, text=True)
    if c.returncode != 0:
        print(c.stderr)
        return 1
    print(f"PDF emitido: {pdf} ({pdf.stat().st_size} bytes)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
