#!/usr/bin/env bash
# QA-13: run the full release pipeline on a deterministic 1,000-paragraph doc.
set -euo pipefail
cd "$(dirname "$0")/.."
source tools/lib/target-dir.sh

BIN="${1:-$DURERO_TARGET_DIR/release/durero}"
if [[ ! -x "$BIN" ]]; then
  cargo build --release --locked -p durero-cli
fi

python3 - "$BIN" "${DURERO_QA13_MAX_SECONDS:-60}" <<'PY'
import os
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

binary = sys.argv[1]
max_seconds = float(sys.argv[2])
rounds = 3
with tempfile.TemporaryDirectory(prefix="durero-qa13-") as temp:
    root = Path(temp)
    source = root / "stress-1000.dur"
    paragraphs = [
        f"Párrafo de carga {i:04d}: Durero compone texto verificable con acentos, "
        "cifras 123.45, referencias entre líneas y medidas tipográficas estables."
        for i in range(1, 1001)
    ]
    source.write_text(
        "title Prueba de estrés de mil párrafos\n"
        "author Durero QA\n"
        "date 2026-12-17\n\n"
        + "\n\n".join(paragraphs)
        + "\n",
        encoding="utf-8",
    )

    timings = []
    output_sizes = []
    for run in range(1, rounds + 1):
        out = root / f"out-{run}"
        out.mkdir()
        start = time.perf_counter()
        result = subprocess.run(
            [binary, str(source), "--out", str(out)],
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            timeout=max_seconds,
            check=False,
        )
        elapsed = time.perf_counter() - start
        if result.returncode != 0:
            raise SystemExit(f"round {run} failed ({result.returncode}):\n{result.stdout}")
        html = out / "stress-1000.html"
        pdf = out / "stress-1000.pdf"
        if not html.is_file() or not pdf.is_file() or html.stat().st_size == 0 or pdf.stat().st_size == 0:
            raise SystemExit(f"round {run} did not emit non-empty HTML and PDF")
        timings.append(elapsed)
        output_sizes.append(html.stat().st_size + pdf.stat().st_size)

median = statistics.median(timings)
worst = max(timings)
if worst > max_seconds:
    raise SystemExit(f"slow run: {worst:.2f}s exceeds {max_seconds:.2f}s")

report = Path(os.environ["DURERO_TARGET_DIR"]) / "qa-13-1000-paragraphs.md"
report.parent.mkdir(parents=True, exist_ok=True)
commit = subprocess.run(["git", "rev-parse", "--short", "HEAD"], text=True, capture_output=True, check=True).stdout.strip()
report.write_text(
    "# QA-13 stress test: 1,000 paragraphs\n\n"
    f"- Commit: {commit}\n- Rounds: {rounds}\n- Threshold per round: {max_seconds:.1f}s\n"
    f"- Median: {median:.3f}s\n- Min: {min(timings):.3f}s\n- Max: {worst:.3f}s\n"
    f"- Output bytes (HTML + PDF): {', '.join(map(str, output_sizes))}\n",
    encoding="utf-8",
)
print(f"QA-13: 1,000 paragraphs × {rounds} release runs; median={median:.3f}s, max={worst:.3f}s (limit {max_seconds:.1f}s)")
print(f"report: {report}")
PY
