#!/usr/bin/env bash
set -euo pipefail

cargo metadata --no-deps --format-version 1 | python3 -c '
import json, sys
metadata = json.load(sys.stdin)
packages = metadata["packages"]
workspace = set(metadata["workspace_members"])
actual = {
    package["name"]: package.get("rust_version")
    for package in packages
    if package["id"] in workspace
}
expected = {"durero-cli", "durero-doc", "durero-pdf", "durero-synth", "durero-template", "durero-verify"}
if set(actual) != expected:
    raise SystemExit(f"workspace crates differ: {sorted(actual)}")
wrong = {name: version for name, version in actual.items() if version != "1.85"}
if wrong:
    raise SystemExit(f"all crates must declare rust-version = 1.85; got {wrong}")
print(f"MSRV: Rust 1.85 declared consistently by {len(actual)} workspace crates")
'
