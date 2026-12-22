#!/usr/bin/env python3
"""DOC/QA gate for RFC-0013 semantic blocks."""
from pathlib import Path

root = Path(__file__).resolve().parent.parent
read = lambda path: (root / path).read_text(encoding="utf-8")

parser = read("crates/durero-doc/src/lib.rs")
spec = read("docs/SPEC.md")
grammar = read("grammar.ebnf")
rfc = read("docs/RFC/0013-bloques-semanticos.md")
rfc_index = read("docs/RFC/README.md")
textmate = read("editors/vscode/durero.tmLanguage.json")
tree_sitter = read("editors/tree-sitter-durero/grammar.js")
query = read("editors/tree-sitter-durero/queries/highlights.scm")
lsp = read("crates/durero-cli/src/lsp.rs")
test = read("crates/durero-cli/tests/integracion.rs")
example = root / "ejemplos/bloques-semanticos.dur"

checks = {
    "RFC-0013 implemented": "Estado: Implementada" in rfc,
    "RFC index implemented": "Bloques semánticos `quote`, `note` y `code` | Implementada" in rfc_index,
    "normative spec section": "### 6.4 Bloques semánticos" in spec,
    "EBNF rules": all(f"{name}_block" in grammar for name in ("quote", "note", "code")),
    "AST variants": all(f"{name.capitalize()}(" in parser for name in ("quote", "note", "code")),
    "parser keywords": all(f'"{name}"' in parser for name in ("quote", "note", "code")),
    "VS Code scopes": all(f"{name}" in textmate for name in ("quote", "note", "code")),
    "Tree-sitter rules": all(f"{name}_block" in tree_sitter for name in ("quote", "note", "code")),
    "Tree-sitter highlighting": all(f"kw_{name}" in query for name in ("quote", "note", "code")),
    "LSP completions": all(f'("{name}",' in lsp for name in ("quote", "note", "code")),
    "integration tests": all(name in test for name in (
        "quote_y_note_tienen_render_semantico_y_estilo_en_pdf_html_epub",
        "code_block_es_literal_monospace_escapado_y_sin_ejecucion",
    )),
    "worked example": example.is_file() and all(name in example.read_text(encoding="utf-8") for name in ("quote", "note", "code")),
}
missing = [name for name, ok in checks.items() if not ok]
if missing:
    raise SystemExit(f"semantic-blocks: missing/inconsistent contracts: {', '.join(missing)}")
print(f"semantic-blocks: {len(checks)} RFC, parser, editor, fixture and test assertions verified")
