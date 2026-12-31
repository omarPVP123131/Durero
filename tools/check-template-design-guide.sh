#!/usr/bin/env bash
# DOC-12: keep template-design documentation aligned with implemented PDF profiles.
set -euo pipefail
cd "$(dirname "$0")/.."

python3 <<'PY'
import pathlib
import re

page = pathlib.Path("docs/TEMPLATE-DESIGN.md")
text = page.read_text()
source = pathlib.Path("crates/durero-pdf/src/layout_config.rs").read_text()
core_source = pathlib.Path("crates/durero-pdf/src/lib.rs").read_text()
cli_source = pathlib.Path("crates/durero-cli/src/main.rs").read_text()

# Key profile facts documented in the guide must remain present in params().
profiles = {
    "Article": ("page_w: PAGE_W", "page_h: PAGE_H", "columns: 1", "ml: 72.0", "mr: 72.0", "mt: 84.0", "mb: 78.0", "body_font: Font::Helv", "body_size: 11.0"),
    "Magazine": ("page_w: PAGE_W", "columns: 2", "gutter: 22.0", "ml: 54.0", "mr: 54.0", "mt: 62.0", "mb: 68.0", "body_font: Font::Times", "body_size: 10.5", "accent: (0.69, 0.13, 0.13)"),
    "Apa": ("page_w: PAGE_W", "columns: 1", "ml: 72.0", "mr: 72.0", "mt: 72.0", "mb: 72.0", "body_font: Font::Times", "body_size: 12.0", "lead: 27.6"),
    "Ieee": ("page_w: PAGE_W", "columns: 2", "gutter: 18.0", "ml: 44.0", "mr: 44.0", "mt: 54.0", "mb: 56.0", "body_font: Font::Times", "body_size: 10.0", "accent: (0.05, 0.18, 0.42)"),
    "Book": ("page_w: PAGE_W", "columns: 1", "ml: 92.0", "mr: 92.0", "mt: 86.0", "mb: 82.0", "body_font: Font::Times", "body_size: 11.2"),
    "Slides": ("page_w: 960.0", "page_h: 540.0", "columns: 1", "ml: 64.0", "mr: 64.0", "mt: 54.0", "mb: 52.0", "body_font: Font::Helv", "body_size: 24.0", "accent: (0.12, 0.35, 0.64)"),
    "PosterA0": ("page_w: 2383.94", "page_h: 3370.39", "ml: 140.0", "mr: 140.0", "mt: 150.0", "mb: 130.0", "body_font: Font::Helv", "body_size: 30.0"),
    "PosterA1": ("page_w: 1683.78", "page_h: 2383.94", "ml: 110.0", "mr: 110.0", "mt: 120.0", "mb: 100.0", "body_font: Font::Helv", "body_size: 22.0"),
    "Letter": ("page_w: PAGE_W", "columns: 1", "ml: 82.0", "mr: 82.0", "mt: 72.0", "mb: 72.0", "body_font: Font::Times", "body_size: 11.5"),
    "Memo": ("page_w: PAGE_W", "columns: 1", "ml: 66.0", "mr: 66.0", "mt: 64.0", "mb: 64.0", "body_font: Font::Helv", "body_size: 10.8", "accent: (0.52, 0.19, 0.12)"),
}

for name, facts in profiles.items():
    match = re.search(rf"Template::{name} => P \{{(.*?)(?=\n\s*Template::|\n\s*}}\n\s*}})", source, flags=re.S)
    if not match:
        raise SystemExit(f"template design: no se encuentra params() para {name}")
    block = match.group(1)
    for fact in facts:
        if fact not in block:
            raise SystemExit(f"template design: cambió {name} en el código; revisar el dato {fact}")
    # Every profile has a corresponding catalog row; aliases share the implementation.
    alias = {"PosterA0": "poster-a0", "PosterA1": "poster-a1"}.get(name, name.lower())
    if f"`{alias}`" not in text:
        raise SystemExit(f"template design: falta el perfil {alias} en la guía")

for source_phrase in ("const PAGE_W: f64 = 595.28", "const PAGE_H: f64 = 841.89"):
    if source_phrase not in core_source:
        raise SystemExit(f"template design: la descripción ya no coincide con el código ({source_phrase})")
for source_phrase in ("--margin", "--page-size", "--theme"):
    if source_phrase not in cli_source:
        raise SystemExit(f"template design: la descripción ya no coincide con el código ({source_phrase})")

for destination in re.findall(r"\[[^\]]+\]\(([^)]+)\)", text):
    if destination.startswith(("https://", "http://", "mailto:", "#")):
        continue
    local = destination.split("#", 1)[0]
    if local and not (page.parent / local).resolve().is_file():
        raise SystemExit(f"template design: enlace local inexistente: {destination}")

print(f"template design: {len(profiles)} perfiles y métricas cotejados con params(); enlaces locales válidos")
PY
