#!/usr/bin/env python3
"""Measure three truly clean, offline Cargo workspace builds and gate at 120s."""
from __future__ import annotations

import os
from pathlib import Path
import platform
import shutil
import statistics
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_TARGET = Path(os.environ.get("CARGO_TARGET_DIR", "target"))
if not DEFAULT_TARGET.is_absolute():
    DEFAULT_TARGET = ROOT / DEFAULT_TARGET
REPORT = Path(os.environ.get("DURERO_COLD_BUILD_REPORT", str(DEFAULT_TARGET / "cold-build-report.md")))
RUNS = 3
LIMIT_MS = 120_000
COMMAND = ["cargo", "build", "--workspace", "--locked", "--offline"]


def toolchain() -> tuple[str, str]:
    rustc = subprocess.run(["rustc", "--version"], cwd=ROOT, check=True, text=True, capture_output=True).stdout.strip()
    details = subprocess.run(["rustc", "-vV"], cwd=ROOT, check=True, text=True, capture_output=True).stdout
    host = next((line.removeprefix("host: ") for line in details.splitlines() if line.startswith("host: ")), "desconocido")
    return rustc, host


def report_text(results: list[tuple[int, int]], rustc: str, host: str, runner: str, commit: str, failed: str | None) -> str:
    lines = [
        "# Medición de compilación fría · ING-18",
        "",
        f"- Commit medido: `{commit}`",
        f"- Runner: `{runner}` · plataforma: `{platform.platform()}`",
        f"- Toolchain: `{rustc}` · host: `{host}`",
        f"- Comando: `{' '.join(COMMAND)}`",
        "- Método: tres ejecuciones secuenciales, cada una con `CARGO_TARGET_DIR` y `CARGO_HOME` nuevos, `CARGO_INCREMENTAL=0`; sin caché de Cargo y en modo offline.",
        f"- Umbral: máximo individual estrictamente menor que 120.000 ms (2 min).",
        "",
        "| Ejecución | Tiempo (ms) | Estado |",
        "|---:|---:|---|",
    ]
    for number, elapsed in results:
        lines.append(f"| {number} | {elapsed} | OK |")
    if failed:
        lines.append(f"\nEjecución fallida: `{failed}`")
    if results:
        values = [elapsed for _, elapsed in results]
        lines.extend([
            "",
            f"- Mediana: **{statistics.median(values):.0f} ms**",
            f"- Máximo: **{max(values)} ms**",
            f"- Compuerta: **{'PASS' if len(results) == RUNS and max(values) < LIMIT_MS and not failed else 'FAIL'}**",
        ])
    else:
        lines.extend(["", "- Sin builds completados.", "- Compuerta: **FAIL**"])
    return "\n".join(lines) + "\n"


def main() -> int:
    rustc, host = toolchain()
    runner = os.environ.get("DURERO_COLD_BUILD_RUNNER", os.environ.get("RUNNER_OS", platform.system()))
    commit = subprocess.run(["git", "rev-parse", "--short", "HEAD"], cwd=ROOT, check=True, text=True, capture_output=True).stdout.strip()
    results: list[tuple[int, int]] = []
    failed: str | None = None
    report_path = REPORT if REPORT.is_absolute() else ROOT / REPORT
    report_path.parent.mkdir(parents=True, exist_ok=True)
    report_path.write_text(report_text(results, rustc, host, runner, commit, failed), encoding="utf-8")

    with tempfile.TemporaryDirectory(prefix="durero-cold-build-") as temp:
        scratch = Path(temp)
        for number in range(1, RUNS + 1):
            run_root = scratch / f"run-{number}"
            cargo_home = run_root / "cargo-home"
            target_dir = run_root / "target"
            cargo_home.mkdir(parents=True)
            target_dir.mkdir(parents=True)
            env = {
                **os.environ,
                "CARGO_HOME": str(cargo_home),
                "CARGO_TARGET_DIR": str(target_dir),
                "RUSTUP_HOME": os.environ.get("RUSTUP_HOME", str(Path.home() / ".rustup")),
                "CARGO_INCREMENTAL": "0",
                "CARGO_NET_OFFLINE": "true",
                "CARGO_TERM_COLOR": "never",
            }
            print(f"ING-18: build frío {number}/{RUNS} (runner={runner}, target aislado)", flush=True)
            start = time.perf_counter()
            result = subprocess.run(
                COMMAND,
                cwd=ROOT,
                env=env,
                text=True,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
            )
            elapsed_ms = round((time.perf_counter() - start) * 1000)
            if result.returncode:
                tail = "\n".join(result.stdout.splitlines()[-100:])
                failed = f"cargo terminó con código {result.returncode}; salida final:\n{tail}"
                (report_path.parent / "cold-build-failure.log").write_text(result.stdout, encoding="utf-8")
                print(failed, file=sys.stderr)
                break
            results.append((number, elapsed_ms))
            report_path.write_text(report_text(results, rustc, host, runner, commit, failed), encoding="utf-8")
            print(f"ING-18: ejecución {number} = {elapsed_ms} ms", flush=True)

    final = report_text(results, rustc, host, runner, commit, failed)
    report_path.write_text(final, encoding="utf-8")
    print(final, flush=True)
    if failed:
        return 1
    if len(results) != RUNS or max(elapsed for _, elapsed in results) >= LIMIT_MS:
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
