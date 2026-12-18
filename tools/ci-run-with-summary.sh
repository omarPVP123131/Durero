#!/usr/bin/env bash
# Run a CI command, preserve its exit status, and publish a bounded,
# token-redacted diagnostic excerpt to the step summary and a public check run.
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
  python3 - "$log_file" "${GITHUB_STEP_SUMMARY:-}" "$title" "$status" "$@" <<'PY'
import json
import os
import pathlib
import re
import shlex
import sys
import urllib.error
import urllib.request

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
body = (
    f"Command exited with code `{status}`: `{command_text}`. "
    "Excerpt is token-redacted and limited to the last 160 lines / 50 KB.\n\n"
    "```text\n"
    f"{excerpt}\n"
    "```"
)

if summary_path:
    with pathlib.Path(summary_path).open("a") as summary:
        summary.write(f"\n## CI failure details — {title}\n\n{body}\n")

# Job logs and summaries can require sign-in even on public repositories.
# Create a public commit check so the diagnostic is queryable anonymously.
token = os.environ.get("GITHUB_TOKEN")
repo = os.environ.get("GITHUB_REPOSITORY")
sha = os.environ.get("GITHUB_SHA")
if token and repo and sha and os.environ.get("GITHUB_EVENT_NAME") == "push":
    payload = {
        "name": f"CI failure diagnostics: {title}",
        "head_sha": sha,
        "status": "completed",
        "conclusion": "failure",
        "output": {"title": f"{title} failed (exit {status})", "summary": body},
    }
    api = os.environ.get("GITHUB_API_URL", "https://api.github.com").rstrip("/")
    request = urllib.request.Request(
        f"{api}/repos/{repo}/check-runs",
        data=json.dumps(payload).encode(),
        headers={
            "Accept": "application/vnd.github+json",
            "Authorization": f"Bearer {token}",
            "Content-Type": "application/json",
            "X-GitHub-Api-Version": "2022-11-28",
        },
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=20) as response:
            print(f"Public failure check created (HTTP {response.status}).", file=sys.stderr)
    except (urllib.error.URLError, TimeoutError) as error:
        print(f"Could not publish public failure check: {error}", file=sys.stderr)
PY
  exit "$status"
fi
