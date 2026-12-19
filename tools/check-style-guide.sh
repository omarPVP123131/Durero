#!/usr/bin/env bash
# DOC-09: validate style-guide structure, local links, and fenced .dur examples.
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

path = pathlib.Path("docs/STYLE-GUIDE.md")
text = path.read_text()
required = (
    "**Regla del lenguaje**",
    "**Recomendación**",
    "### Regla del lenguaje:",
    "### Recomendado:",
    "## Errores comunes",
    "no es una nueva restricción del compilador",
)
for phrase in required:
    if phrase not in text:
        raise SystemExit(f"style guide: falta la distinción o sección requerida: {phrase}")

for target in ("SPEC.md", "COOKBOOK.md", "TEMPLATES.md", "DIAGNOSTICS.md", "QUICKSTART.md"):
    if not re.search(r"\]\(" + re.escape(target) + r"(?:#[^)]+)?\)", text):
        raise SystemExit(f"style guide: falta enlace a {target}")

for destination in re.findall(r"\[[^\]]+\]\(([^)]+)\)", text):
    if destination.startswith(("https://", "http://", "mailto:", "#")):
        continue
    local = destination.split("#", 1)[0]
    if local and not (path.parent / local).resolve().is_file():
        raise SystemExit(f"style guide: enlace local inexistente: {destination}")

examples = re.findall(r"```dur\n(.*?)\n```", text, flags=re.S)
if not examples:
    raise SystemExit("style guide: falta al menos un ejemplo .dur ejecutable")

binary = pathlib.Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(prefix="durero-style-") as directory:
    root = pathlib.Path(directory)
    for number, source in enumerate(examples, 1):
        document = root / f"style-{number:02}.dur"
        document.write_text(source + "\n")
        result = subprocess.run(
            [str(binary), "check", str(document)],
            capture_output=True,
            text=True,
            check=False,
        )
        if result.returncode:
            sys.stderr.write(result.stdout)
            sys.stderr.write(result.stderr)
            raise SystemExit(f"style guide: ejemplo .dur #{number} no verifica")

print(f"style guide: reglas/recomendaciones distinguidas, enlaces válidos, {len(examples)} ejemplo(s) .dur verificado(s)")
PY
