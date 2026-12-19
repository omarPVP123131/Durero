#!/usr/bin/env bash
# REN-04: dependency-free release benchmark across the canonical documents.
set -euo pipefail
cd "$(dirname "$0")/.."
source tools/lib/target-dir.sh

rounds="${BENCH_ROUNDS:-5}"
if ! [[ "$rounds" =~ ^[1-9][0-9]*$ ]]; then
  echo "benchmarks: BENCH_ROUNDS debe ser un entero positivo" >&2
  exit 2
fi

cargo build --release --locked -p durero-cli
BIN="$DURERO_TARGET_DIR/release/durero"
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
RAW="$WORK/raw.tsv"
: > "$RAW"

for file in ejemplos/*.dur; do
  stem=$(basename "$file" .dur)
  out="$WORK/$stem"
  mkdir -p "$out"
  for ((round = 1; round <= rounds; round++)); do
    log="$WORK/run.log"
    if ! "$BIN" "$file" --out "$out" --timings >"$log" 2>&1; then
      echo "benchmarks: falló $file (ronda $round)" >&2
      cat "$log" >&2
      exit 1
    fi
    awk -v doc="$stem" -v round="$round" \
      '/^\[time\] (parse|synth|verify|html|pdf|total) / { print doc "\t" round "\t" $2 "\t" $3 }' \
      "$log" >> "$RAW"
  done
done

REPORT="${BENCHMARK_OUT:-$DURERO_TARGET_DIR/benchmarks.csv}"
mkdir -p "$(dirname "$REPORT")"
python3 - "$RAW" "$REPORT" "$rounds" <<'PY'
import csv
import statistics
import subprocess
import sys
import tomllib
from collections import defaultdict
from pathlib import Path

raw_path, report_path, rounds = Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3])
rows = defaultdict(list)
with raw_path.open(encoding="utf-8") as source:
    for line in source:
        document, run, phase, value = line.rstrip("\n").split("\t")
        rows[(document, phase)].append(float(value))
if not rows:
    raise SystemExit("benchmarks: no se capturaron mediciones")
for key, values in rows.items():
    if len(values) != rounds:
        raise SystemExit(f"benchmarks: {key} tiene {len(values)} mediciones; se esperaban {rounds}")

with report_path.open("w", newline="", encoding="utf-8") as target:
    writer = csv.writer(target)
    writer.writerow(["document", "phase", "rounds", "median_ms", "min_ms", "max_ms"])
    for (document, phase), values in sorted(rows.items()):
        writer.writerow([document, phase, len(values), f"{statistics.median(values):.3f}", f"{min(values):.3f}", f"{max(values):.3f}"])

version = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
commit = subprocess.check_output(["git", "rev-parse", "--short", "HEAD"], text=True).strip()
print(f"release: Durero {version} | commit {commit} | {rounds} rondas")
print(f"reporte: {report_path}")
print("documento, fase, mediana ms, mínimo ms, máximo ms")
for (document, phase), values in sorted(rows.items()):
    print(f"{document}, {phase}, {statistics.median(values):.3f}, {min(values):.3f}, {max(values):.3f}")
PY
