#!/usr/bin/env bash
# DOC-11: verify tutorial links, its source, and emitted PDF/HTML artifacts.
set -euo pipefail
cd "$(dirname "$0")/.."
source tools/lib/target-dir.sh

BIN=$DURERO_TARGET_DIR/debug/durero
if [ ! -x "$BIN" ]; then
  cargo build --locked -p durero-cli
fi

python3 - "$BIN" <<'PY'
import pathlib
import re
import subprocess
import sys
import tempfile

page = pathlib.Path("docs/TUTORIAL-FIGURAS-TABLAS.md")
text = page.read_text()
source = pathlib.Path("ejemplos/tutorial/figuras-tablas.dur")
source_text = source.read_text()

for phrase in ("## 1. Define la tabla", "## 2. Añade la figura", "## 3. Valida antes de emitir", "## 4. Genera PDF y HTML", "## 5. Revisa el PDF"):
    if phrase not in text:
        raise SystemExit(f"figures tutorial: falta la sección {phrase}")
for phrase in ("caption ", "source ", "alt ", "width ", "label fig:", "{ref:fig:", "table", "end"): 
    if phrase not in source_text:
        raise SystemExit(f"figures tutorial: la fuente ejecutable no contiene {phrase!r}")

for destination in re.findall(r"\[[^\]]+\]\(([^)]+)\)", text):
    if destination.startswith(("https://", "http://", "mailto:", "#")):
        continue
    local = destination.split("#", 1)[0]
    if local and not (page.parent / local).resolve().is_file():
        raise SystemExit(f"figures tutorial: enlace local inexistente: {destination}")

binary = pathlib.Path(sys.argv[1]).resolve()
def run(*args):
    result = subprocess.run([str(binary), *map(str, args)], capture_output=True, text=True, check=False)
    if result.returncode:
        sys.stderr.write(result.stdout)
        sys.stderr.write(result.stderr)
        raise SystemExit(f"figures tutorial: falló durero {' '.join(map(str, args))}")
    return result.stdout + result.stderr

run("check", source)
with tempfile.TemporaryDirectory(prefix="durero-tutorial-") as directory:
    output = pathlib.Path(directory) / "out"
    run(source, "--out", output)
    pdf = output / "figuras-tablas.pdf"
    html = output / "figuras-tablas.html"
    for artifact in (pdf, html):
        if not artifact.is_file() or artifact.stat().st_size == 0:
            raise SystemExit(f"figures tutorial: falta artefacto no vacío: {artifact.name}")
    info = run("pdfinfo", pdf)
    if "páginas" not in info.lower() and "pages" not in info.lower():
        raise SystemExit("figures tutorial: pdfinfo no informó el número de páginas")

print("figures tutorial: enlaces, fuente, check, PDF/HTML y pdfinfo verificados")
PY
