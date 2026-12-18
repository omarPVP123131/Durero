#!/usr/bin/env bash
# Run a CI command, preserving its exit status and publishing a bounded,
# token-redacted diagnostic excerpt to the GitHub Actions job summary on failure.
set -uo pipefail

if (($# < 3)); then
  echo "usage: $0 <summary-title> <log-path> <command> [args…]" >&2
  exit 2
fi

title=$1
log_file=$2
shift 2
mkdir -p "$(dirname "$log_file")"

if "$@" >"$log_file" 2>&1; then
  cat "$log_file"
  exit 0
else
  status=$?
  cat "$log_file"
  if [[ -n "${GITHUB_STEP_SUMMARY:-}" ]]; then
    python3 - "$log_file" "$GITHUB_STEP_SUMMARY" "$title" "$status" "$@" <<'PY'
import pathlib
import re
import shlex
import sys

log_path, summary_path, title, status, *command = sys.argv[1:]
text = pathlib.Path(log_path).read_text(errors="replace")
# Prevent accidental publication of common GitHub tokens or bearer credentials.
text = re.sub(r"(?i)\b(?:gh[pousr]_[A-Za-z0-9_]{20,}|github_pat_[A-Za-z0-9_]{20,})\b", "[REDACTED_TOKEN]", text)
text = re.sub(r"(?i)(Bearer\s+)[A-Za-z0-9._~+/-]+=*", r"\1[REDACTED]", text)
text = re.sub(r"(?im)^(.*(?:TOKEN|PASSWORD|SECRET|PRIVATE_KEY)\s*[:=]\s*).+$", r"\1[REDACTED]", text)
lines = text.splitlines()
excerpt = "\n".join(lines[-160:])
if len(excerpt) > 50_000:
    excerpt = excerpt[-50_000:]
command_text = shlex.join(command)
with pathlib.Path(summary_path).open("a") as summary:
    summary.write(
        f"\n## CI failure details — {title}\n\n"
        f"Command exited with code `{status}`: `{command_text}`. "
        "Excerpt is token-redacted and limited to the last 160 lines / 50 KB.\n\n"
        "```text\n"
        f"{excerpt}\n"
        "```\n"
    )
PY
  fi
  exit "$status"
fi
