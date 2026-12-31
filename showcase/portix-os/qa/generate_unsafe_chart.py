#!/usr/bin/env python3
"""Regenera la figura de bloques unsafe leyendo los datos del showcase .dur.

Requiere Pillow para el PNG que incrusta Durero. El SVG se emite como fuente
vectorial legible y ambos formatos llevan el mismo corte y valores.
"""
from __future__ import annotations

import argparse
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_SOURCE = ROOT / "portix-showcase.dur"
DEFAULT_PNG = ROOT / "images" / "unsafe-per-module.png"
DEFAULT_SVG = ROOT / "images" / "unsafe-per-module.svg"
COLORS = {
    "paper": "#F4F1E8",
    "ink": "#14253D",
    "coral": "#E85D3F",
    "muted": "#64748B",
    "rule": "#C7D0D8",
}


def extract(source: str) -> tuple[str, str, list[tuple[str, int]]]:
    cut = re.search(r"árbol\s+([0-9a-f]+)\s+\((\d{4}-\d{2}-\d{2})\)", source)
    if not cut:
        raise SystemExit("No hallé commit y fecha del corte en el encabezado del .dur")
    constants = {
        name: int(value)
        for name, value in re.findall(
            r"^const\s+(\w+)\s*:\s*\w+\s*=\s*(\d+)\s*;\s*$",
            source,
            re.MULTILINE,
        )
    }
    block = re.search(
        r"(?ms)^table\s*\nMódulo del núcleo\s*\|[^\n]*\n(.*?)^end\s*$",
        source,
    )
    if not block:
        raise SystemExit("No hallé la tabla de módulos unsafe en el .dur")
    rows: list[tuple[str, int]] = []
    for line in block.group(1).splitlines():
        match = re.fullmatch(r"(.+?)\s*\|\s*\{(\w+)\}\s*", line.strip())
        if not match:
            continue
        label, variable = match.groups()
        if "Total verificado" in label:
            continue
        label = label.replace("`", "").replace("**", "").strip()
        short = label.removeprefix("kernel/src/")
        if label == "archivos sueltos":
            short = label
        if variable not in constants:
            raise SystemExit(f"La fila {label!r} referencia una constante inexistente: {variable}")
        rows.append((short, constants[variable]))
    if len(rows) != 14:
        raise SystemExit(f"Esperaba 14 módulos en la tabla; encontré {len(rows)}")
    total = constants.get("unsafe_blocks")
    if total is None or sum(value for _, value in rows) != total:
        raise SystemExit("La suma del gráfico no coincide con unsafe_blocks")
    return cut.group(1), cut.group(2), rows


def make_svg(commit: str, date: str, rows: list[tuple[str, int]]) -> str:
    width, height = 1600, 900
    left, right = 340, 1465
    top, row_step, bar_h = 72, 54, 30
    maximum = max(value for _, value in rows)
    total = sum(value for _, value in rows)
    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">',
        f'<rect width="{width}" height="{height}" fill="{COLORS["paper"]}"/>',
        f'<line x1="{left}" y1="{top-15}" x2="{left}" y2="{top+row_step*(len(rows)-1)+bar_h+11}" stroke="{COLORS["ink"]}" stroke-width="2"/>',
    ]
    for index, (label, value) in enumerate(rows):
        y = top + index * row_step
        bar_w = (right - left - 88) * value / maximum
        color = COLORS["coral"] if index < 5 else COLORS["muted"]
        escaped = (label.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;"))
        parts.extend([
            f'<text x="60" y="{y+bar_h-3}" font-family="Liberation Sans, Arial, sans-serif" font-size="30" fill="{COLORS["ink"]}">{escaped}</text>',
            f'<rect x="{left+1}" y="{y}" width="{bar_w:.1f}" height="{bar_h}" rx="3" fill="{color}"/>',
            f'<text x="{left+bar_w+13:.1f}" y="{y+bar_h-3}" font-family="Liberation Sans, Arial, sans-serif" font-size="29" font-weight="700" fill="{COLORS["ink"]}">{value}</text>',
        ])
    parts.append("</svg>")
    return "\n".join(parts) + "\n"


def make_png(svg_rows: list[tuple[str, int]], commit: str, date: str, path: Path) -> None:
    try:
        from PIL import Image, ImageDraw, ImageFont
    except ImportError as exc:
        raise SystemExit("Para generar el PNG instala Pillow (python -m pip install Pillow)") from exc
    scale = 2
    width, height = 1600, 900
    image = Image.new("RGB", (width * scale, height * scale), COLORS["paper"])
    draw = ImageDraw.Draw(image)
    serif = ROOT / "fonts" / "LiberationSerif-Regular.ttf"
    sans = ROOT / "fonts" / "LiberationSans-Regular.ttf"
    title_font = ImageFont.truetype(str(serif), 42 * scale)
    body_font = ImageFont.truetype(str(sans), 22 * scale)
    subtitle_font = ImageFont.truetype(str(sans), 21 * scale)
    value_font = ImageFont.truetype(str(sans), 21 * scale)
    ink, coral, muted, rule, paper = (COLORS[key] for key in ("ink", "coral", "muted", "rule", "paper"))
    draw.text((60 * scale, 30 * scale), "Bloques unsafe por módulo del núcleo", font=title_font, fill=ink)
    total = sum(value for _, value in svg_rows)
    draw.text((60 * scale, 94 * scale), f"Corte {commit} · {date} · {total} bloques", font=subtitle_font, fill=muted)
    draw.line((60 * scale, 151 * scale, 1540 * scale, 151 * scale), fill=rule, width=2 * scale)
    left, right, top, row_step, bar_h = 340, 1465, 192, 48, 26
    maximum = max(value for _, value in svg_rows)
    draw.line((left * scale, (top - 15) * scale, left * scale, (top + row_step * (len(svg_rows) - 1) + bar_h + 11) * scale), fill=ink, width=2 * scale)
    for index, (label, value) in enumerate(svg_rows):
        y = top + index * row_step
        bar_w = (right - left - 88) * value / maximum
        draw.text((60 * scale, (y - 1) * scale), label, font=body_font, fill=ink)
        draw.rounded_rectangle((left * scale, y * scale, (left + bar_w) * scale, (y + bar_h) * scale), radius=3 * scale, fill=coral if index < 5 else muted)
        draw.text(((left + bar_w + 13) * scale, (y - 1) * scale), str(value), font=value_font, fill=ink)
    image.resize((width, height), Image.Resampling.LANCZOS).save(path, format="PNG", optimize=True)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, default=DEFAULT_SOURCE)
    parser.add_argument("--png", type=Path, default=DEFAULT_PNG)
    parser.add_argument("--svg", type=Path, default=DEFAULT_SVG)
    args = parser.parse_args()
    commit, date, rows = extract(args.source.read_text(encoding="utf-8"))
    args.png.parent.mkdir(parents=True, exist_ok=True)
    args.svg.parent.mkdir(parents=True, exist_ok=True)
    args.svg.write_text(make_svg(commit, date, rows), encoding="utf-8")
    make_png(rows, commit, date, args.png)
    print(f"Figura regenerada desde {args.source}: {len(rows)} filas, {sum(v for _, v in rows)} bloques, corte {commit} ({date})")
    print(f"PNG: {args.png}\nSVG: {args.svg}")


if __name__ == "__main__":
    main()
