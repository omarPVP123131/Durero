#!/usr/bin/env python3
"""ING-17: guard GitHub Pages publishing against accidental broad access."""
from pathlib import Path
import re

root = Path(__file__).resolve().parents[1]
workflow = (root / ".github/workflows/ci.yml").read_text(encoding="utf-8")
site_doc = (root / "docs/SITE.md").read_text(encoding="utf-8")


def job(name: str) -> str:
    match = re.search(rf"(?ms)^  {re.escape(name)}:\n(.*?)(?=^  [A-Za-z0-9_-]+:\n|\Z)", workflow)
    assert match, f"falta el job {name}"
    return match.group(1)


test_job = job("test")
publish = job("publish-docs")
assert "python3 tools/build-docs-site.py --output \"$DURERO_TARGET_DIR/docs-site\"" in (root / "tools/check-all.sh").read_text()
assert "cancel-in-progress: ${{ github.ref != 'refs/heads/main' }}" in workflow
assert "if: github.event_name == 'push' && github.ref == 'refs/heads/main'" in test_job
assert "uses: actions/upload-pages-artifact@v4" in test_job
assert "path: ${{ env.CARGO_TARGET_DIR }}/docs-site/" in test_job
assert "pages: write" not in test_job and "id-token: write" not in test_job
assert "if: github.event_name == 'push' && github.ref == 'refs/heads/main'" in publish
assert "needs: [test, toolchain-matrix, cold-build, target-dir-smoke, cross-platform]" in publish
assert "uses: actions/deploy-pages@v4" in publish
assert "name: github-pages" in publish and "steps.deployment.outputs.page_url" in publish
assert "cancel-in-progress: false" in publish
permissions = re.search(r"(?ms)^    permissions:\n((?:^      [^\n]+\n)+)", publish)
assert permissions, "el deploy requiere permisos explícitos y acotados"
granted = {line.strip() for line in permissions.group(1).splitlines()}
assert granted == {"pages: write", "id-token: write"}, f"permisos Pages inesperados: {sorted(granted)}"
assert "contents: write" not in publish and "secrets." not in publish
assert "GH_TOKEN" not in publish and "GITHUB_TOKEN" not in publish
assert "actions/checkout" not in publish
assert "pages: write" in site_doc and "id-token: write" in site_doc
assert "Pages" in site_doc and "GitHub Actions" in site_doc
print("ING-17 Pages: build gated, deploy solo en main y job aislado con pages/id-token write")
