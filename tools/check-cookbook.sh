#!/usr/bin/env bash
# DOC-08: validate recipe structure, local links, and every fenced .dur example.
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

cookbook = pathlib.Path("docs/COOKBOOK.md")
text = cookbook.read_text()
recipes = list(re.finditer(r"(?m)^### Receta (\d{2}) — (.+)$", text))
expected = [f"{n:02}" for n in range(1, 31)]
actual = [match.group(1) for match in recipes]
if actual != expected:
    raise SystemExit(f"cookbook: se esperaban 30 recetas 01–30; se encontraron {actual}")

for index, match in enumerate(recipes):
    end = recipes[index + 1].start() if index + 1 < len(recipes) else text.index("## Siguiente lectura")
    section = text[match.start():end]
    for required in ("**Objetivo:**", "**Comprueba:**"):
        if required not in section:
            raise SystemExit(f"cookbook: receta {match.group(1)} sin {required}")
    if "```" not in section:
        raise SystemExit(f"cookbook: receta {match.group(1)} sin ejemplo de comando o fuente")

# Validate repository-local Markdown destinations. External links are not fetched.
for destination in re.findall(r"\[[^\]]+\]\(([^)]+)\)", text):
    if destination.startswith(("https://", "http://", "mailto:", "#")):
        continue
    path = destination.split("#", 1)[0]
    if path and not (cookbook.parent / path).resolve().is_file():
        raise SystemExit(f"cookbook: enlace local inexistente: {destination}")

examples = re.findall(r"```dur\n(.*?)\n```", text, flags=re.S)
if len(examples) < 10:
    raise SystemExit(f"cookbook: se esperaban al menos 10 ejemplos .dur ejecutables; hay {len(examples)}")

binary = pathlib.Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(prefix="durero-cookbook-") as directory:
    root = pathlib.Path(directory)
    for number, source in enumerate(examples, 1):
        document = root / f"receta-{number:02}.dur"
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
            raise SystemExit(f"cookbook: ejemplo .dur #{number} no verifica")

print(f"cookbook: 30 recetas, enlaces locales válidos, {len(examples)} ejemplos .dur verificados")
PY
