#!/usr/bin/env bash
# ECO-14: smoke-test each starter by initializing a project and rendering it.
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
import shutil
import subprocess
import sys
import tempfile

readme = pathlib.Path("plantillas/README.md")
text = readme.read_text()
expected = {"informe", "articulo-academico", "presupuesto"}
actual = {p.parent.name for p in pathlib.Path("plantillas").glob("*/main.dur")}
if actual != expected:
    raise SystemExit(f"starter templates: esperadas {sorted(expected)}, halladas {sorted(actual)}")

for link in re.findall(r"\[[^\]]+\]\(([^)]+)\)", text):
    if link.startswith(("https://", "http://", "mailto:", "#")):
        continue
    target = link.split("#", 1)[0]
    if target and not (readme.parent / target).resolve().is_file():
        raise SystemExit(f"starter templates: enlace inexistente: {link}")

for license_name in ("LICENSE-MIT", "LICENSE-APACHE"):
    if not pathlib.Path(license_name).is_file():
        raise SystemExit(f"starter templates: falta la licencia raíz {license_name}")

binary = pathlib.Path(sys.argv[1]).resolve()
def run(*args):
    result = subprocess.run([str(binary), *map(str, args)], capture_output=True, text=True, check=False)
    if result.returncode:
        sys.stderr.write(result.stdout)
        sys.stderr.write(result.stderr)
        raise SystemExit(f"starter templates: falló durero {' '.join(map(str, args))}")
    return result.stdout + result.stderr

with tempfile.TemporaryDirectory(prefix="durero-starters-") as directory:
    root = pathlib.Path(directory)
    for name in sorted(expected):
        project = root / name
        run("init", project)
        shutil.copyfile(pathlib.Path("plantillas") / name / "main.dur", project / "main.dur")
        run("check", project / "main.dur")
        output = project / "out"
        run(project / "main.dur", "--out", output)
        for extension in ("pdf", "html"):
            artifact = output / f"main.{extension}"
            if not artifact.is_file() or artifact.stat().st_size == 0:
                raise SystemExit(f"starter templates: {name} no produjo main.{extension}")

print("starter templates: 3 proyectos inicializados, verificados y emitidos en PDF/HTML")
PY
