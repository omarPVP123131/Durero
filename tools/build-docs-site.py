#!/usr/bin/env python3
"""Build a self-contained, reproducible static documentation site with Durero."""
from __future__ import annotations

import argparse
import hashlib
import json
from html import escape
from html.parser import HTMLParser
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "docs/site-src"
TARGET_DIR = Path(os.environ.get("CARGO_TARGET_DIR", "target"))
if not TARGET_DIR.is_absolute():
    TARGET_DIR = ROOT / TARGET_DIR
TARGET_DIR = TARGET_DIR.resolve()
CSS = r"""
.docs-site-nav { border-bottom: 1px solid #d0d7de; margin: 0 auto 2rem; max-width: 58rem; padding: 1rem; }
.docs-site-nav strong { display: block; font-size: 1.05rem; margin-bottom: .6rem; }
.docs-site-nav ul { display: flex; flex-wrap: wrap; gap: .5rem 1rem; list-style: none; margin: 0; padding: 0; }
.docs-site-nav a { color: #0969da; }
.docs-site-search { background: #f6f8fa; border: 1px solid #d0d7de; border-radius: .6rem; margin: 0 auto 1.5rem; max-width: 58rem; padding: 1rem; }
.docs-site-search label { display: block; font-weight: 650; }
.docs-site-search input { box-sizing: border-box; display: block; font: inherit; margin-top: .4rem; max-width: 36rem; padding: .55rem; width: 100%; }
.docs-site-search p { margin: .5rem 0 0; }
.docs-site-nav li[hidden] { display: none; }
@media (max-width: 42rem) { .docs-site-nav ul { flex-direction: column; } }
"""
SEARCH_HTML = (
    '<section class="docs-site-search" aria-label="Buscar documentación">'
    '<label for="docs-search">Buscar en las páginas</label>'
    '<input id="docs-search" type="search" autocomplete="off" '
    'placeholder="Por ejemplo: diagnósticos o migración">'
    '<p id="docs-search-status" aria-live="polite">Se puede buscar por título y contenido.</p>'
    "</section>"
)
SEARCH_JS = r"""
<script>(()=>{
 const input=document.getElementById('docs-search');
 const status=document.getElementById('docs-search-status');
 const items=[...document.querySelectorAll('.docs-site-nav [data-page]')];
 if(!input||!status||!items.length)return;
 const fold=s=>s.normalize('NFD').replace(/[\u0300-\u036f]/g,'').toLocaleLowerCase();
 const update=()=>{
   const q=fold(input.value.trim());let visible=0;
   for(const a of items){const li=a.closest('li');const match=!q||fold(a.dataset.search).includes(q);li.hidden=!match;if(match)visible++;}
   status.textContent=q?`${visible} página(s) coinciden.`:'Se puede buscar por título y contenido.';
 };
 input.addEventListener('input',update);
})();</script>
"""


class PageParser(HTMLParser):
    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.ids: set[str] = set()
        self.links: list[tuple[str, str]] = []
        self.text: list[str] = []

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        values = dict(attrs)
        if values.get("id"):
            self.ids.add(values["id"] or "")
        if values.get("href"):
            self.links.append(("href", values["href"] or ""))
        if values.get("src"):
            self.links.append(("src", values["src"] or ""))
        if tag in {"script", "style"}:
            self._skip_text = True
        elif tag in {"p", "h1", "h2", "h3", "li", "td", "th", "a", "summary"}:
            self._skip_text = False

    def handle_endtag(self, tag: str) -> None:
        if tag in {"script", "style"}:
            self._skip_text = False

    def handle_data(self, data: str) -> None:
        if not getattr(self, "_skip_text", False):
            self.text.append(data)


def source_title(path: Path) -> str:
    text = path.read_text(encoding="utf-8")
    match = re.search(r"(?m)^title\s+(.+?)\s*$", text)
    if not match:
        raise ValueError(f"falta la línea title en {path.relative_to(ROOT)}")
    return match.group(1).strip()


def file_digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def compile_cli() -> Path:
    env = {**os.environ, "CARGO_TERM_COLOR": "never"}
    metadata = subprocess.run(
        ["cargo", "metadata", "--no-deps", "--format-version", "1"], cwd=ROOT, env=env,
        text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
    )
    if metadata.returncode:
        raise RuntimeError(f"cargo metadata falló:\n{metadata.stdout}{metadata.stderr}")
    target = Path(json.loads(metadata.stdout)["target_directory"])
    binary = target / "debug" / ("durero.exe" if os.name == "nt" else "durero")
    expected_version = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
    if binary.is_file():
        probe = subprocess.run([str(binary), "--version"], text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        rust_sources = [p for p in (ROOT / "crates").rglob("*.rs") if p.name != "ci.rs"]
        newest_source = max((p.stat().st_mtime for p in rust_sources), default=0)
        if (probe.returncode == 0 and f"durero {expected_version} " in probe.stdout
                and binary.stat().st_mtime >= newest_source):
            return binary

    # CI's test/clippy steps usually leave the workspace binary in CARGO_TARGET_DIR/debug.
    # A fresh checkout falls back to a locked workspace build; CARGO_TARGET_DIR is
    # resolved through Cargo metadata rather than assumed to be ./target.
    env.setdefault("CARGO_PROFILE_DEV_DEBUG", "0")
    build = subprocess.run(
        ["cargo", "build", "--locked", "-p", "durero-cli"], cwd=ROOT, env=env,
        text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
    )
    if build.returncode:
        raise RuntimeError(f"no se pudo compilar durero-cli:\n{build.stdout}{build.stderr}")
    if not binary.is_file():
        raise RuntimeError(f"no se encuentra el ejecutable compilado: {binary}")
    return binary


def decorate_page(html: str, site_title: str, page_title: str, pages: list[tuple[str, str, str]], page_name: str, search_texts: dict[str, str]) -> str:
    if "<main>\n" not in html or "<style>" not in html or "</body>" not in html:
        raise ValueError(f"salida HTML de Durero con estructura inesperada: {page_name}")
    nav_items = []
    for name, nav_title, _ in pages:
        nav_items.append(
            f'<li><a data-page="1" data-search="{escape(search_texts[name], quote=True)}" '
            f'href="{escape(name, quote=True)}">{escape(nav_title)}</a></li>'
        )
    nav = (
        '<nav class="docs-site-nav" aria-label="Navegación del sitio">'
        f'<strong><a href="index.html">{escape(site_title)}</a></strong>'
        "<ul>" + "".join(nav_items) + "</ul></nav>\n"
    )
    html = html.replace("<main>\n", "<main>\n" + nav, 1)
    if page_name == "index.html":
        html = html.replace("<main>\n" + nav, "<main>\n" + nav + SEARCH_HTML + "\n", 1)
        html = html.replace("</body>", SEARCH_JS + "\n</body>", 1)
    html = html.replace("<title>Documento verificable</title>", f"<title>{escape(page_title)} · Durero</title>", 1)
    return html.replace("<style>", "<style>\n" + CSS + "\n", 1)


def validate_site(site: Path, pages: list[tuple[str, str, str]]) -> None:
    titles = {name: title for name, title, _ in pages}
    parsed: dict[str, PageParser] = {}
    for name, _, _ in pages:
        page_path = site / name
        if not page_path.is_file():
            raise ValueError(f"Durero no produjo {name}")
        html = page_path.read_text(encoding="utf-8")
        if f"<title>{escape(titles[name])} · Durero</title>" not in html:
            raise ValueError(f"título HTML no corresponde a la fuente en {name}")
        if re.search(r"(?i)@import\s|url\(\s*['\"]?https?:|(?:src|href)=['\"]https?://", html):
            raise ValueError(f"recurso o stylesheet remoto no fijado en {name}")
        parser = PageParser()
        parser.feed(html)
        parsed[name] = parser

    for name, page in parsed.items():
        for kind, href in page.links:
            split = urlsplit(href)
            if split.scheme or split.netloc or href.startswith("//"):
                raise ValueError(f"enlace/recurso externo no permitido en {name}: {href}")
            if kind == "src" and not href.startswith("data:"):
                target = (site / unquote(split.path)).resolve()
                try:
                    target.relative_to(site.resolve())
                except ValueError as exc:
                    raise ValueError(f"recurso fuera del sitio en {name}: {href}") from exc
                if not target.is_file():
                    raise ValueError(f"recurso local ausente en {name}: {href}")
            if kind != "href":
                continue
            path_part = unquote(split.path)
            target_file = (site / path_part).resolve() if path_part else (site / name).resolve()
            try:
                target_file.relative_to(site.resolve())
            except ValueError as exc:
                raise ValueError(f"enlace fuera del sitio en {name}: {href}") from exc
            if not target_file.is_file():
                raise ValueError(f"enlace local roto en {name}: {href}")
            if split.fragment:
                target_name = target_file.relative_to(site.resolve()).as_posix()
                if split.fragment not in parsed[target_name].ids:
                    raise ValueError(f"fragmento local inexistente en {name}: {href}")

    if "index.html" not in titles or len(pages) < 4:
        raise ValueError("el sitio requiere index.html y al menos tres páginas documentales")
    index = (site / "index.html").read_text(encoding="utf-8")
    if 'id="docs-search"' not in index or "docs-search-status" not in index:
        raise ValueError("el índice debe incluir el control de búsqueda accesible")
    for name, title, _ in pages:
        if f'href="{escape(name, quote=True)}"' not in index:
            raise ValueError(f"el índice no enlaza la página {title} ({name})")


def build_once(out: Path, pages: list[tuple[str, str, str]], binary: Path) -> None:
    out.mkdir(parents=True, exist_ok=True)
    for name, _, _ in pages:
        source = SOURCE / f"{name.removesuffix('.html')}.dur"
        page_out = out / (".durero-tmp-" + name.removesuffix(".html"))
        page_out.mkdir(parents=True)
        result = subprocess.run(
            [str(binary), str(source), "--html", "--out", str(page_out)],
            cwd=ROOT,
            env={**os.environ, "CARGO_TERM_COLOR": "never"},
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        if result.returncode:
            raise RuntimeError(
                f"Durero falló al generar {source.relative_to(ROOT)}:\n{result.stdout}{result.stderr}"
            )
        generated = page_out / name
        if not generated.is_file():
            raise RuntimeError(f"Durero terminó sin generar {generated}")
        shutil.move(str(generated), str(out / name))
        shutil.rmtree(page_out)

    texts: dict[str, str] = {}
    for name, _, _ in pages:
        page = PageParser()
        page.feed((out / name).read_text(encoding="utf-8"))
        texts[name] = " ".join(" ".join(page.text).split())
    for name, title, _ in pages:
        original = (out / name).read_text(encoding="utf-8")
        (out / name).write_text(
            decorate_page(original, "Durero · Documentación", title, pages, name, texts),
            encoding="utf-8",
            newline="\n",
        )
    validate_site(out, pages)


def tree_digests(directory: Path) -> dict[str, str]:
    return {p.relative_to(directory).as_posix(): file_digest(p) for p in sorted(directory.rglob("*")) if p.is_file()}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", default=str(TARGET_DIR / "docs-site"), help="directorio de salida (default: CARGO_TARGET_DIR/docs-site)")
    args = parser.parse_args()
    source_files = sorted(SOURCE.glob("*.dur"))
    if not source_files:
        print(f"No hay fuentes .dur en {SOURCE}", file=sys.stderr)
        return 1
    pages = [(p.stem + ".html", source_title(p), p.name) for p in source_files]
    names = [p[0] for p in pages]
    if len(names) != len(set(names)):
        print("Hay nombres de página duplicados", file=sys.stderr)
        return 1

    try:
        binary = compile_cli()
        with tempfile.TemporaryDirectory(prefix="durero-site-") as temp:
            temp_root = Path(temp)
            first, second = temp_root / "first", temp_root / "second"
            build_once(first, pages, binary)
            build_once(second, pages, binary)
            first_digests, second_digests = tree_digests(first), tree_digests(second)
            if first_digests != second_digests:
                changed = sorted(set(first_digests) | set(second_digests))
                changed = [p for p in changed if first_digests.get(p) != second_digests.get(p)]
                raise ValueError("el build no es reproducible; difieren: " + ", ".join(changed))
            destination = (ROOT / args.output).resolve() if not Path(args.output).is_absolute() else Path(args.output).resolve()
            target_root = TARGET_DIR
            try:
                destination.relative_to(target_root)
            except ValueError as exc:
                raise ValueError("el directorio de salida debe estar dentro de CARGO_TARGET_DIR") from exc
            if destination == target_root or SOURCE.resolve() in destination.parents:
                raise ValueError("el directorio de salida debe ser un subdirectorio seguro de CARGO_TARGET_DIR")
            if destination.exists():
                shutil.rmtree(destination)
            shutil.copytree(first, destination)
            try:
                display_destination = destination.relative_to(ROOT)
            except ValueError:
                display_destination = destination
            print(f"DOC-14 site: {len(pages)} páginas Durero, enlaces locales y 2 builds idénticos; salida {display_destination}")
    except (OSError, RuntimeError, ValueError) as exc:
        print(f"DOC-14 site: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
