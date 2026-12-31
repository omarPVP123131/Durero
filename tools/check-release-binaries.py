#!/usr/bin/env python3
"""Check native release-binary matrix, bundled checker, smoke test and gates."""
from pathlib import Path

root = Path(__file__).resolve().parents[1]
workflow = (root / ".github/workflows/release-binaries.yml").read_text(encoding="utf-8")
packager = (root / "tools/package-release-binary.py").read_text(encoding="utf-8")
versioning = " ".join((root / "docs/VERSIONING.md").read_text(encoding="utf-8").split())
quickstart = " ".join((root / "docs/QUICKSTART.md").read_text(encoding="utf-8").split())

for target in (
    "x86_64-unknown-linux-gnu",
    "x86_64-pc-windows-msvc",
    "aarch64-apple-darwin",
):
    assert f"target: {target}" in workflow, f"missing build target {target}"
assert "x86_64-apple-darwin" not in workflow
assert "workflow_run:" in workflow and "workflow_dispatch:" in workflow
assert "github.event.workflow_run.conclusion == 'success'" in workflow
assert "[publish-binaries:" in workflow
assert "ref: ${{ needs.resolve-release.outputs.tag }}" in workflow
assert workflow.index("actions/setup-python@v5") < workflow.index("Verificar que el tag y Cargo.toml coincidan")
assert "tooling/tools/install-abada.py --target" in workflow
assert "tooling/tools/package-release-binary.py source/tools/package-release-binary.py" in workflow
assert "path: source/dist/*" in workflow
assert "cargo build --locked --release --target" in workflow
assert "tools/package-release-binary.py" in workflow
assert "actions/upload-artifact@v4" in workflow
assert "actions/download-artifact@v4" in workflow
assert 'gh release upload "$RELEASE_TAG" dist/* --clobber --repo "$GITHUB_REPOSITORY"' in workflow
assert workflow.count('--repo "$GITHUB_REPOSITORY"') == 4, "all gh release commands must select the repository explicitly"
assert "contents: write" in workflow

for required in (
    '"--version"', '"init"', '"check"', '"main.pdf"', '"main.html"',
    "hashlib.sha256", '"LICENSE-APACHE"', '"LICENSE-MIT"',
    '"DURERO_ABADA_BIN"', '"abada-release.json"', '"abada_checker.exe"',
):
    assert required in packager, f"packaging/smoke-test helper missing {required}"

for phrase in ("Linux x86_64", "Windows x86_64", "Apple Silicon arm64"):
    assert phrase in versioning and phrase in quickstart, f"documentation missing {phrase}"
assert "upstream no ofrece ese asset compatible" in versioning
assert "upstream no ofrece ese target" in quickstart

check_all = (root / "tools/check-all.sh").read_text(encoding="utf-8")
assert "check-release-binaries.py" in check_all
print("release binaries: three supported targets, bundled SHA-verified checker, smoke tests and gated upload verified")
