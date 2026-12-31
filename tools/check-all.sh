#!/usr/bin/env bash
# tools/check-all.sh — la compuerta única del proyecto (ING-19)
#
# QA-11: `set -o pipefail` para que un fallo dentro de una tubería
# (`cargo test … | grep …`) NO quede enmascarado por el éxito del último
# eslabón; antes, un test rojo pasaba la compuerta si `grep` encontraba
# «test result» en la salida.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
source tools/lib/target-dir.sh
BIN="$DURERO_TARGET_DIR/debug/durero"
echo "== build binario para la compuerta"; cargo build --locked -p durero-cli
echo "== cargo check --workspace --locked"; cargo check --workspace --locked 2>&1 | tail -1
echo "== cargo test (todos los crates, --locked)"
TEST_OUT=$(cargo test --workspace --locked 2>&1) || { echo "$TEST_OUT" | grep -E "FAILED|panicked|error\[" | head -20; echo "check-all: FALLAN TESTS"; exit 1; }
echo "$TEST_OUT" | grep -E "test result" | tail -8
echo "== arnés"; ./conformance/conformance.sh | tail -1
echo "== ejemplos"; for f in examples/*.dur; do "$BIN" "$f" --out /tmp/check-all >/dev/null 2>&1 && echo "  ok $f" || { echo "  FALLA $f"; exit 1; }; done
echo "== corpus malformado (QA-04)"; bash tools/check-malformed-corpus.sh "$BIN"
echo "== rendimiento 1000 párrafos (QA-13)"; bash tools/check-stress-1000.sh
echo "== manual de plantillas (DOC-07)"; bash tools/check-template-manual.sh
echo "== recetario verificado (DOC-08)"; bash tools/check-cookbook.sh
echo "== guía de estilo .dur (DOC-09)"; bash tools/check-style-guide.sh
echo "== tutorial de figuras y tablas (DOC-11)"; bash tools/check-figures-tables-tutorial.sh
echo "== guía de diseño de plantillas (DOC-12)"; bash tools/check-template-design-guide.sh
echo "== proyectos iniciales (ECO-14)"; bash tools/check-starter-templates.sh
echo "== extensión VS Code (HER-16)"; bash tools/check-vscode-extension.sh
echo "== servidor local (HER-11)"; bash tools/check-serve.sh
echo "== configuración de contenedor (ECO-05)"; python3 tools/test-container-config.py
echo "== guía de contribución (DOC-13)"; bash tools/check-contributing.sh
echo "== línea de congelación (GOB-07)"; bash tools/check-freeze-policy.sh
echo "== plantilla de notas de versión (GOB-10)"; bash tools/check-release-template.sh
echo "== registro de decisiones (GOB-11)"; bash tools/check-decisions.sh
echo "== auditoría de compatibilidad beta (GOB-08)"; python3 tools/check-compatibility-audit.py
echo "== guía de migración beta (DOC-15)"; python3 tools/check-migration-guide.py
echo "== sitio documental reproducible (DOC-14)"; python3 tools/build-docs-site.py --output "$DURERO_TARGET_DIR/docs-site"
echo "== publicación protegida del sitio (ING-17)"; python3 tools/check-pages-workflow.py
echo "== compuerta de build en frío (ING-18)"; python3 tools/check-cold-build-config.py
echo "== CARGO_TARGET_DIR personalizado (ING-22)"; bash tools/check-target-dir-config.sh
echo "== registro de ADR (ING-23)"; python3 tools/check-adrs.py
echo "== revisión de preparación beta (GOB-12)"; python3 tools/check-beta-readiness.py
echo "== CI nativo Windows/macOS"; python3 tools/check-cross-platform-ci.py
echo "== binarios de release Linux/Windows/macOS"; python3 tools/check-release-binaries.py
echo "== contrato RFC-0012 de plantillas (PLA-24)"; python3 tools/check-template-rfc.py
echo "== contrato de bloques semánticos RFC-0013"; python3 tools/check-semantic-blocks.py
echo "== contrato RFC-0014 de sistema de diseño .durt"; python3 tools/check-rfc-0014.py
echo "== contrato RFC-0015 de Unicode PDF base"; python3 tools/check-rfc-0015.py
echo "== determinismo (QA-11)"; bash tools/check-determinism.sh | tail -1
echo "check-all: OK"
