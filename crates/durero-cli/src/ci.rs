//! Validación mínima del workflow de CI (ING-07), sin dependencias de YAML.

/// ¿El workflow nombra todos los pasos que exige la compuerta?
#[allow(dead_code)]
pub fn ci_has_steps(yaml: &str) -> bool {
    let need = [
        "cargo clippy --workspace --all-targets --locked -- -D warnings",
        "cargo fmt --package durero-doc --package durero-template --package durero-synth --package durero-verify --package durero-pdf --package durero-cli -- --check",
        "check-all.sh",
        "check-release-size.sh",
        "check-deny.sh",
        "check-toolchain.sh",
        "check-msrv.sh",
        "tools/install-abada.py --target auto",
        "check-coverage.sh",
        "check-docs.sh",
        "check-versioning-policy.sh",
        "check-corpus.sh",
        "check-pdf-integrity.sh",
        "bench-release.sh",
        "check-quickstart.sh",
        "check-diagnostics-doc.sh",
        "bash tools/check-container.sh",
    ];
    need.iter().all(|n| yaml.contains(n))
}

/// Pasos `- name:` declarados (para contar y mostrar).
#[allow(dead_code)]
pub fn ci_step_names(yaml: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in yaml.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("- name:") {
            out.push(rest.trim().to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const CI: &str = include_str!("../../../.github/workflows/ci.yml");
    const CI_SUMMARY: &str = include_str!("../../../tools/ci-run-with-summary.sh");
    const CHECK_ALL: &str = include_str!("../../../tools/check-all.sh");
    const MALFORMED_CHECK: &str = include_str!("../../../tools/check-malformed-corpus.sh");
    const STRESS_CHECK: &str = include_str!("../../../tools/check-stress-1000.sh");
    const TEMPLATE_CHECK: &str = include_str!("../../../tools/check-template-manual.sh");
    const TEMPLATE_RFC_CHECK: &str = include_str!("../../../tools/check-template-rfc.py");
    const COOKBOOK_CHECK: &str = include_str!("../../../tools/check-cookbook.sh");
    const STYLE_GUIDE_CHECK: &str = include_str!("../../../tools/check-style-guide.sh");
    const FIGURES_TABLES_TUTORIAL_CHECK: &str =
        include_str!("../../../tools/check-figures-tables-tutorial.sh");
    const TEMPLATE_DESIGN_CHECK: &str =
        include_str!("../../../tools/check-template-design-guide.sh");
    const STARTER_TEMPLATES_CHECK: &str = include_str!("../../../tools/check-starter-templates.sh");
    const VSCODE_EXTENSION_CHECK: &str = include_str!("../../../tools/check-vscode-extension.sh");
    const SERVE_CHECK: &str = include_str!("../../../tools/check-serve.sh");
    const SERVE_TEST: &str = include_str!("../../../tools/test-durero-serve.py");
    const CONTAINER_CHECK: &str = include_str!("../../../tools/check-container.sh");
    const CONTAINER_TEST: &str = include_str!("../../../tools/test-container-config.py");
    const CONTAINER_DOC: &str = include_str!("../../../docs/CONTAINER.md");
    const COMPATIBILITY_DOC: &str = include_str!("../../../docs/COMPATIBILITY.md");
    const COMPATIBILITY_CHECK: &str = include_str!("../../../tools/check-compatibility-audit.py");
    const MIGRATION_DOC: &str = include_str!("../../../docs/MIGRATION-0.1.md");
    const MIGRATION_CHECK: &str = include_str!("../../../tools/check-migration-guide.py");
    const SITE_DOC: &str = include_str!("../../../docs/SITE.md");
    const SITE_BUILDER: &str = include_str!("../../../tools/build-docs-site.py");
    const SITE_INDEX: &str = include_str!("../../../docs/site-src/index.dur");
    const PAGES_CHECK: &str = include_str!("../../../tools/check-pages-workflow.py");
    const COLD_BUILD_CHECK: &str = include_str!("../../../tools/check-cold-build-config.py");
    const COLD_BUILD_BENCH: &str = include_str!("../../../tools/bench-cold-build.py");
    const COLD_BUILD_DOC: &str = include_str!("../../../docs/BUILD-PERFORMANCE.md");
    const ADR_INDEX: &str = include_str!("../../../docs/adr/README.md");
    const ADR_DOC: &str = include_str!("../../../docs/adr/0001-generated-docs-site.md");
    const ADR_CHECK: &str = include_str!("../../../tools/check-adrs.py");
    const CONTRIBUTING_CHECK: &str = include_str!("../../../tools/check-contributing.sh");
    const FREEZE_CHECK: &str = include_str!("../../../tools/check-freeze-policy.sh");
    const RELEASE_TEMPLATE: &str = include_str!("../../../docs/RELEASE_NOTES_TEMPLATE.md");
    const RELEASE_TEMPLATE_CHECK: &str = include_str!("../../../tools/check-release-template.sh");
    const DECISIONS: &str = include_str!("../../../docs/DECISIONS.md");
    const DECISIONS_CHECK: &str = include_str!("../../../tools/check-decisions.sh");
    const COVERAGE: &str = include_str!("../../../tools/check-coverage.sh");
    const RELEASE_SIZE: &str = include_str!("../../../tools/check-release-size.sh");
    const DENY: &str = include_str!("../../../deny.toml");
    const DENY_CHECK: &str = include_str!("../../../tools/check-deny.sh");
    const TOOLCHAIN: &str = include_str!("../../../rust-toolchain.toml");
    const TOOLCHAIN_CHECK: &str = include_str!("../../../tools/check-toolchain.sh");
    const MSRV_CHECK: &str = include_str!("../../../tools/check-msrv.sh");
    const MSRV_DOC: &str = include_str!("../../../docs/MSRV.md");
    const ROOT_CARGO: &str = include_str!("../../../Cargo.toml");
    const PDF_CHECK: &str = include_str!("../../../tools/check-pdf-integrity.sh");
    const BENCH: &str = include_str!("../../../tools/benchmarks.sh");
    const RELEASE_BENCH: &str = include_str!("../../../tools/bench-release.sh");
    const DIAGNOSTICS: &str = include_str!("../../../docs/DIAGNOSTICS.md");
    const DIAGNOSTICS_CHECK: &str = include_str!("../../../tools/check-diagnostics-doc.sh");
    const ABADA_DIAGNOSTICS_LOCK: &str = include_str!("../../../tools/abada-diagnostics.lock.json");

    #[test]
    fn ci_yaml_tiene_los_pasos() {
        assert!(ci_has_steps(CI), "faltan pasos en ci.yml");
        let names = ci_step_names(CI);
        assert!(names.len() >= 6, "pasos: {:?}", names);
        assert!(names.iter().any(|n| n.contains("Compuerta única")));
        assert!(CI.contains("on:"), "declara disparadores");
        assert!(CI.contains("runs-on: ubuntu-latest"));
        assert!(CI.contains("components: clippy, rustfmt, llvm-tools-preview"));
        assert!(CI.contains("cargo clippy --workspace --all-targets --locked -- -D warnings"));
        assert!(CI.contains("cargo +stable install cargo-deny --locked --version 0.22.3"));
        assert!(CI.contains("bash tools/check-deny.sh"));
        assert!(DENY.contains("multiple-versions = \"deny\""));
        assert!(DENY.contains("unknown-registry = \"deny\""));
        assert!(DENY_CHECK.contains("cargo +stable deny check"));
        assert!(TOOLCHAIN.contains("channel = \"1.85.1\""));
        assert!(TOOLCHAIN.contains("\"clippy\", \"rustfmt\""));
        assert!(TOOLCHAIN_CHECK.contains("expected=1.85.1"));
        assert!(CI.contains("bash tools/check-toolchain.sh"));
        assert!(CI.contains("toolchain: [\"1.85.1\", \"stable\"]"));
        assert!(CI.contains("uses: dtolnay/rust-toolchain@stable"));
        assert!(
            CI.contains("rustup toolchain install \"${{ matrix.toolchain }}\" --profile minimal")
        );
        assert!(CI.contains("cargo +${{ matrix.toolchain }} test --workspace --locked"));
        assert!(CI.contains("tags: [\"v*\"]"));
        assert!(CI.contains("publish-release:"));
        assert!(CI.contains(
            "needs: [test, toolchain-matrix, cold-build, target-dir-smoke, cross-platform]"
        ));
        assert!(CI.contains("contents: write"));
        assert!(CI.contains("git archive --format=tar"));
        assert!(CI.contains("sha256sum"));
        assert!(CI.contains("gh release create \"$RELEASE_TAG\""));
        assert!(CI.contains("ci-run-with-summary.sh"));
        assert!(CI.contains("checks: write"));
        assert!(CI.contains("GITHUB_TOKEN: ${{ github.token }}"));
        assert!(CI_SUMMARY.contains("/check-runs"));
        assert!(CI_SUMMARY.contains("GITHUB_STEP_SUMMARY"));
        assert!(CI_SUMMARY.contains("REDACTED_TOKEN"));
        assert!(CI_SUMMARY.contains("160 lines"));
        assert!(CI.contains("bash tools/check-msrv.sh"));
        assert!(ROOT_CARGO.contains("rust-version = \"1.85\""));
        assert!(MSRV_CHECK.contains("rust_version"));
        assert!(MSRV_DOC.contains("1.85.1") && MSRV_DOC.contains("stable"));
        assert!(CI.contains("cargo fmt --package durero-doc"));
        assert!(CHECK_ALL.contains("cargo check --workspace --locked"));
        assert!(CHECK_ALL.contains("cargo test --workspace --locked"));
        assert!(CHECK_ALL.contains("conformance/conformance.sh"));
        assert!(CHECK_ALL.contains("check-determinism.sh"));
        assert!(CHECK_ALL.contains("check-malformed-corpus.sh"));
        assert!(CHECK_ALL.contains("check-stress-1000.sh"));
        assert!(CHECK_ALL.contains("check-template-manual.sh"));
        assert!(CHECK_ALL.contains("check-template-rfc.py"));
        assert!(TEMPLATE_RFC_CHECK.contains("durt_version = 1"));
        assert!(TEMPLATE_RFC_CHECK.contains("TrueType outlines"));
        assert!(TEMPLATE_CHECK.contains("Template::from_name"));
        assert!(CHECK_ALL.contains("check-cookbook.sh"));
        assert!(COOKBOOK_CHECK.contains("Receta (\\d{2})"));
        assert!(COOKBOOK_CHECK.contains("durero-cookbook-"));
        assert!(CHECK_ALL.contains("check-style-guide.sh"));
        assert!(STYLE_GUIDE_CHECK.contains("Regla del lenguaje"));
        assert!(STYLE_GUIDE_CHECK.contains("durero-style-"));
        assert!(CHECK_ALL.contains("check-figures-tables-tutorial.sh"));
        assert!(FIGURES_TABLES_TUTORIAL_CHECK.contains("figures-tables.dur"));
        assert!(FIGURES_TABLES_TUTORIAL_CHECK.contains("pdfinfo"));
        assert!(CHECK_ALL.contains("check-template-design-guide.sh"));
        assert!(TEMPLATE_DESIGN_CHECK.contains("PosterA0"));
        assert!(TEMPLATE_DESIGN_CHECK.contains("params()"));
        assert!(CHECK_ALL.contains("check-starter-templates.sh"));
        assert!(STARTER_TEMPLATES_CHECK.contains("academic-article"));
        assert!(STARTER_TEMPLATES_CHECK.contains("durero-starters-"));
        assert!(CHECK_ALL.contains("check-vscode-extension.sh"));
        assert!(VSCODE_EXTENSION_CHECK.contains("test-vscode-lsp.js"));
        assert!(VSCODE_EXTENSION_CHECK.contains("registerCompletionItemProvider"));
        assert!(CHECK_ALL.contains("check-serve.sh"));
        assert!(SERVE_CHECK.contains("test-durero-serve.py"));
        assert!(SERVE_TEST.contains("loopback HTTP"));
        assert!(SERVE_TEST.contains("No se pudo compilar el documento"));
        assert!(CHECK_ALL.contains("test-container-config.py"));
        assert!(CONTAINER_CHECK.contains("--network=none"));
        assert!(CONTAINER_TEST.contains("durero check templates/report/main.dur"));
        assert!(CONTAINER_DOC.contains("ECO-05"));
        assert!(CHECK_ALL.contains("check-compatibility-audit.py"));
        assert!(COMPATIBILITY_CHECK.contains("docs/DIAGNOSTICS.md"));
        assert!(COMPATIBILITY_DOC.contains("Auditoría GOB-08"));
        assert!(CHECK_ALL.contains("check-migration-guide.py"));
        assert!(MIGRATION_CHECK.contains("COMPATIBILITY.md"));
        assert!(MIGRATION_DOC.contains("Guía de migración hacia Durero 0.1.0"));
        assert!(CHECK_ALL.contains("build-docs-site.py"));
        assert!(SITE_BUILDER.contains("el build no es reproducible"));
        assert!(SITE_BUILDER.contains("recurso o stylesheet remoto no fijado"));
        assert!(SITE_INDEX.contains("[Inicio rápido](quickstart.html)"));
        assert!(SITE_DOC.contains("target/docs-site/"));
        assert!(CHECK_ALL.contains("check-pages-workflow.py"));
        assert!(PAGES_CHECK.contains("pages: write") && PAGES_CHECK.contains("id-token: write"));
        assert!(PAGES_CHECK.contains("actions/deploy-pages@v4"));
        assert!(CHECK_ALL.contains("check-cold-build-config.py"));
        assert!(COLD_BUILD_CHECK.contains("RUNS = 3"));
        assert!(CI.contains("CARGO_TARGET_DIR: /tmp/durero-custom-target"));
        assert!(COLD_BUILD_BENCH.contains("CARGO_TARGET_DIR"));
        assert!(COLD_BUILD_DOC.contains("120.000 ms"));
        assert!(ADR_INDEX.contains("ADR-0001") && ADR_INDEX.contains("ADR-0003"));
        assert!(ADR_DOC.contains("Alternativas consideradas"));
        assert!(ADR_CHECK.contains("ancla inexistente"));
        assert!(CHECK_ALL.contains("check-adrs.py"));
        assert!(CHECK_ALL.contains("check-contributing.sh"));
        assert!(CONTRIBUTING_CHECK.contains("CONTRIBUTING.md"));
        assert!(CHECK_ALL.contains("check-freeze-policy.sh"));
        assert!(FREEZE_CHECK.contains("v1.1"));
        assert!(FREEZE_CHECK.contains("v2.0"));
        assert!(CHECK_ALL.contains("check-release-template.sh"));
        assert!(RELEASE_TEMPLATE.contains("### Seguridad"));
        assert!(RELEASE_TEMPLATE_CHECK.contains("tools/check-all.sh"));
        assert!(CHECK_ALL.contains("check-decisions.sh"));
        assert!(DECISIONS.contains("## D-0001") && DECISIONS.contains("## D-0005"));
        assert!(DECISIONS_CHECK.contains("duplicate decision ID"));
        assert!(STRESS_CHECK.contains("range(1, 1001)"));
        assert!(STRESS_CHECK.contains("rounds = 3"));
        assert!(CI.contains("${{ env.CARGO_TARGET_DIR }}/qa-13-1000-paragraphs.md"));
        assert!(MALFORMED_CHECK.contains("timeout 10s"));
        assert!(MALFORMED_CHECK.contains("expected diagnostics"));
        let p = |s: &str| CHECK_ALL.find(s).unwrap_or(usize::MAX);
        assert!(p("cargo check --workspace --locked") < p("cargo test --workspace --locked"));
        assert!(!COVERAGE.contains("abada-src"));
        assert!(COVERAGE.contains("--fail-under-lines 80"));
        assert!(RELEASE_SIZE.contains("limit=5000000"));
        assert!(CI.contains("sudo apt-get install --yes qpdf mupdf-tools"));
        assert!(PDF_CHECK.contains("qpdf --check"));
        assert!(PDF_CHECK.contains("mutool info"));
        assert!(BENCH.contains("BENCH_ROUNDS"));
        assert!(BENCH.contains("statistics.median"));
        assert!(BENCH.contains("$DURERO_TARGET_DIR/benchmarks.csv"));
        assert!(RELEASE_BENCH.contains("wc -c"));
        assert!(RELEASE_BENCH.contains("tools/benchmarks.sh"));
        assert!(RELEASE_BENCH.contains("release-benchmark.md"));
        assert!(DIAGNOSTICS.contains("`D0101`"));
        assert!(DIAGNOSTICS.contains("`E9990`"));
        assert!(DIAGNOSTICS_CHECK.contains("abada-diagnostics.lock.json"));
        assert!(ABADA_DIAGNOSTICS_LOCK.contains("E0702"));
    }
}
