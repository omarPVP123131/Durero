#!/usr/bin/env python3
"""Reproducible screen/Chromium-print capture and basic integrity checks for FASE-141."""
from __future__ import annotations

import argparse
import collections
import html
import json
import os
import re
import sys
import unicodedata
from pathlib import Path

from playwright.sync_api import sync_playwright
import fitz

DEFAULT_CHROMIUM = "/opt/playwright/browsers/chromium-1247/chrome-linux64/chrome"
TOKEN_RE = re.compile(r"[\wÀ-ÿ]+(?:['’][\wÀ-ÿ]+)*", re.UNICODE)


def tokens(value: str) -> collections.Counter[str]:
    normalized = unicodedata.normalize("NFKC", value).lower()
    return collections.Counter(TOKEN_RE.findall(normalized))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--html", required=True, type=Path, help="Generated HTML file")
    parser.add_argument("--native-pdf", required=True, type=Path, help="Durero-generated PDF")
    parser.add_argument("--out", required=True, type=Path, help="Capture output directory")
    parser.add_argument("--chromium", default=os.environ.get("CHROMIUM_PATH", DEFAULT_CHROMIUM))
    args = parser.parse_args()

    html_path = args.html.resolve()
    native_pdf_path = args.native_pdf.resolve()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    source = html_path.read_text(encoding="utf-8")
    main_match = re.search(r"<main\b[^>]*>(.*?)</main\s*>", source, re.I | re.S)
    if not main_match:
        raise SystemExit("No <main> document body found in HTML")
    main_text = html.unescape(re.sub(r"<[^>]*>", " ", main_match.group(1)))

    failed_requests: list[str] = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(
            headless=True,
            executable_path=args.chromium,
            args=["--no-sandbox"],
        )
        page = browser.new_page(
            viewport={"width": 794, "height": 1123}, device_scale_factor=1
        )
        page.on("requestfailed", lambda request: failed_requests.append(request.url))
        page.goto(html_path.as_uri(), wait_until="networkidle")
        page.evaluate("document.fonts.ready")
        browser_metrics = page.evaluate(
            """() => ({
              width: document.documentElement.scrollWidth,
              height: document.documentElement.scrollHeight,
              fonts: [...document.fonts].map(f => ({family:f.family, status:f.status})),
              images: [...document.images].map(i => ({src:i.currentSrc.slice(0,48), width:i.naturalWidth, height:i.naturalHeight})),
              regions: Object.fromEntries(['.durt-cover-region','.durt-body-region','.durt-header-region','.durt-footer-region'].map(selector => {
                const e=document.querySelector(selector); if (!e) return [selector,null];
                const r=e.getBoundingClientRect(), c=getComputedStyle(e);
                return [selector,{x:r.x,y:r.y,width:r.width,height:r.height,scrollWidth:e.scrollWidth,clientWidth:e.clientWidth,horizontalOverflowPx:Math.max(0,e.scrollWidth-e.clientWidth),position:c.position}];
              })),
              typography: Object.fromEntries(['.durt-cover-region h1.doc','.durt-cover-region .byline','.toc-title','.durt-cover-region blockquote.quote','.durt-header-region','.durt-body-region h2'].map(selector => {
                const e=document.querySelector(selector); if (!e) return [selector,null];
                const c=getComputedStyle(e);
                return [selector,{fontFamily:c.fontFamily,fontSizePt:parseFloat(c.fontSize)*.75,fontWeight:c.fontWeight,lineHeightPt:parseFloat(c.lineHeight)*.75,color:c.color}];
              })),
              folioNodes: document.querySelectorAll('.durt-page-number').length
            })"""
        )
        page.screenshot(path=str(out / "html-screen.png"), full_page=True)
        chromium_pdf_path = out / "chromium-print.pdf"
        page.pdf(
            path=str(chromium_pdf_path),
            format="A4",
            print_background=True,
            prefer_css_page_size=True,
        )
        browser.close()

    chromium_pdf = fitz.open(chromium_pdf_path)
    native_pdf = fitz.open(native_pdf_path)
    chromium_text: list[str] = []
    outside_text_spans: list[dict[str, object]] = []
    chromium_images: list[dict[str, object]] = []
    for index, pdf_page in enumerate(chromium_pdf, start=1):
        chromium_text.append(pdf_page.get_text())
        width, height = pdf_page.rect.width, pdf_page.rect.height
        for block in pdf_page.get_text("dict")["blocks"]:
            for line in block.get("lines", []):
                for span in line["spans"]:
                    x0, y0, x1, y1 = span["bbox"]
                    if x0 < -0.5 or y0 < -0.5 or x1 > width + 0.5 or y1 > height + 0.5:
                        outside_text_spans.append(
                            {"page": index, "text": span["text"], "bbox": span["bbox"]}
                        )
        for image in pdf_page.get_image_info(xrefs=True):
            chromium_images.append(
                {
                    "page": index,
                    "width": image["width"],
                    "height": image["height"],
                    "bbox": image["bbox"],
                }
            )
        pdf_page.get_pixmap(matrix=fitz.Matrix(1, 1), alpha=False).save(
            out / f"chromium-print-page-{index}.png"
        )

    fitz.TOOLS.reset_mupdf_warnings()
    for index, pdf_page in enumerate(native_pdf, start=1):
        pdf_page.get_pixmap(matrix=fitz.Matrix(1, 1), alpha=False).save(
            out / f"native-page-{index}.png"
        )
    native_rasterizer_warnings = fitz.TOOLS.mupdf_warnings()

    html_tokens = tokens(main_text)
    chromium_tokens = tokens(" ".join(chromium_text))
    missing = html_tokens - chromium_tokens
    metrics = {
        "chromium_executable": args.chromium,
        "viewport_css_px": [794, 1123],
        "device_scale_factor": 1,
        "browser": browser_metrics,
        "failed_requests": failed_requests,
        "native_pdf_pages": len(native_pdf),
        "chromium_pdf_pages": len(chromium_pdf),
        "chromium_page_sizes_pt": [
            [round(page.rect.width, 2), round(page.rect.height, 2)] for page in chromium_pdf
        ],
        "html_main_token_count": sum(html_tokens.values()),
        "chromium_pdf_token_count": sum(chromium_tokens.values()),
        "missing_html_main_tokens": dict(missing),
        "text_spans_outside_page": outside_text_spans,
        "chromium_pdf_images": chromium_images,
        "native_rasterizer_warnings": native_rasterizer_warnings,
        "color_measurement_note": "MuPDF ICC raster warnings are recorded; no automated colorimetric claim is made.",
    }
    (out / "capture-report.json").write_text(
        json.dumps(metrics, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(json.dumps(metrics, ensure_ascii=False, indent=2))
    checks_ok = (
        not failed_requests
        and not missing
        and not outside_text_spans
        and browser_metrics["folioNodes"] == 0
        and browser_metrics["regions"][".durt-body-region"]["horizontalOverflowPx"] == 0
        and all(image["width"] > 0 and image["height"] > 0 for image in browser_metrics["images"])
    )
    return 0 if checks_ok else 1


if __name__ == "__main__":
    sys.exit(main())
