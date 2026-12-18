#!/usr/bin/env bash
# DOC-07: keep the user manual in sync with the canonical template parser.
set -euo pipefail
cd "$(dirname "$0")/.."
python3 - <<'PY'
import re
from pathlib import Path

source = Path("crates/durero-doc/src/lib.rs").read_text(encoding="utf-8")
cli = Path("crates/durero-cli/src/main.rs").read_text(encoding="utf-8")
manual = Path("docs/TEMPLATES.md").read_text(encoding="utf-8")
match = re.search(
    r"pub fn from_name\(s: &str\) -> Option<Template> \{\s*Some\(match s \{(.*?)\n\s*_ => return None",
    source,
    re.S,
)
if not match:
    raise SystemExit("DOC-07: unable to inspect Template::from_name")
names = re.findall(r'"([a-z][a-z0-9-]*)"', match.group(1))
missing = [name for name in names if not re.search(rf"^### {re.escape(name)}(?:\s|$)", manual, re.M)]
if missing:
    raise SystemExit(f"DOC-07: missing template/alias sections: {', '.join(missing)}")
for option in ("--theme", "--page-size", "--margin", "--check"):
    if option not in manual or option not in cli:
        raise SystemExit(f"DOC-07: missing documented/implemented CLI option {option}")
print(f"template manual: {len(names)} template names/aliases documented and CLI options covered")
PY
