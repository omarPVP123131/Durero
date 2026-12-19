#!/usr/bin/env bash
# HER-16: validate the VS Code extension package and exercise the bundled LSP.
set -euo pipefail
cd "$(dirname "$0")/.."
source tools/lib/target-dir.sh

BIN=$DURERO_TARGET_DIR/debug/durero
if [ ! -x "$BIN" ]; then
  cargo build --locked -p durero-cli
fi

node --check editors/vscode/extension.js
node tools/test-vscode-lsp.js "$BIN"
python3 <<'PY'
import json
import pathlib

root = pathlib.Path("editors/vscode")
manifest = json.loads((root / "package.json").read_text())
assert manifest.get("main") == "./extension.js", "package.json no declara activation entrypoint"
assert "onLanguage:durero" in manifest.get("activationEvents", []), "falta activación para .dur"

language = next(item for item in manifest["contributes"]["languages"] if item["id"] == "durero")
assert ".dur" in language["extensions"]
for relative in (manifest["main"], language["configuration"], manifest["contributes"]["grammars"][0]["path"]):
    assert (root / relative).is_file(), f"recurso declarado ausente: {relative}"

commands = {item["command"] for item in manifest["contributes"].get("commands", [])}
assert "durero.restartLanguageServer" in commands
extension = (root / "extension.js").read_text()
for provider in ("registerCompletionItemProvider", "registerDefinitionProvider", "registerDocumentFormattingEditProvider"):
    assert provider in extension, f"falta proveedor LSP {provider}"
assert "publishDiagnostics" in extension and "['lsp']" in extension

for resource in ("durero.tmLanguage.json", "language-configuration.json"):
    json.loads((root / resource).read_text())
print("VS Code extension: manifiesto, gramática, configuración y proveedores validados")
PY
