#!/usr/bin/env python3
"""GOB-08: keep the v0.1 compatibility inventory anchored to the sources."""
from pathlib import Path
import tomllib

root = Path(__file__).resolve().parents[1]
doc = (root / "docs/COMPATIBILITY.md").read_text(encoding="utf-8")
versioning = (root / "docs/VERSIONING.md").read_text(encoding="utf-8")
cli = (root / "crates/durero-cli/src/main.rs").read_text(encoding="utf-8")
diagnostics = (root / "docs/DIAGNOSTICS.md").read_text(encoding="utf-8")

manifest = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
version = manifest["workspace"]["package"]["version"]
assert f"instantánea de `v{version}`" in doc, "inventario no identifica la versión auditada"
assert "0.0.x → 0.1.0" in versioning and "0.1.x → 1.0.0" in versioning

for crate in ("durero-doc", "durero-synth", "durero-verify", "durero-pdf"):
    assert f"`{crate}`" in doc, f"inventario omite {crate}"
for public_item in ("`Document`", "`parse`", "`Synthesis`", "`synthesize(&Document)`", "`VerifyOutcome`", "`verify(...)`", "`render_with_layout`"):
    assert public_item in doc, f"inventario omite API Rust visible: {public_item}"
for command in ("init", "check", "fmt", "watch", "serve", "lsp", "pdfinfo"):
    assert f'args[0] == "{command}"' in cli, f"comando CLI no cotejado: {command}"
for flag in ("--port", "--interval", "--times", "--tounicode", "--help", "-h", "-V"):
    assert flag in cli and flag in doc, f"opción de subcomando no cotejada: {flag}"
for flag in ("--html", "--no-pdf", "--epub", "--out", "--check", "--stats", "--timings", "--typography-report", "--embed", "--theme", "--page-size", "--margin", "--ttf", "--version", "--format"):
    assert flag in cli, f"opción CLI no cotejada: {flag}"
assert "identificadores estables" in diagnostics
assert all(code in diagnostics for code in ("D0101", "D0121", "D0210", "D0211", "D0900", "D0901", "W0100", "W0101", "W0200"))
assert "D/W conservan ID y significado" in doc
contract = (root / "docs/CLI-CONTRACT-0.1.md").read_text(encoding="utf-8")
for requirement in (
    "schema_version",
    "values",
    "contracts",
    "span",
    "timings_ms",
    "tounicode_maps",
    "`didChange`",
    "0` | La operación solicitada terminó correctamente",
    "conserva el contenido textual",
    "fuera del contrato",
):
    assert requirement in contract, f"contrato CLI 0.1 incompleto: {requirement}"
assert "--format human|json" in contract
assert "No se publica en crates.io" in (root / "CHANGELOG.md").read_text(encoding="utf-8")

print(f"GOB-08 compatibility inventory: {version}; CLI/reportes/LSP/salidas cotejados")
