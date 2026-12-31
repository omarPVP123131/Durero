# Revisión de preparación beta — APTO CONDICIONAL

**Fecha de revisión:** 2026-12-17  
**Nota:** snapshot histórico previo a ADR-0004 implementada; sus referencias a `../abada-src`, cobertura y CI describen aquella revisión, no el estado actual. La fuente vigente es [`ARCHITECTURE.md`](ARCHITECTURE.md) y [ADR-0004](adr/0004-abada-release-adapter.md).
**Base revisada:** contrato implementado en `a67f3e8`, docs validados en `c686e04`;
cierre de versión `v0.1.0` en preparación.
**Objetivo:** verificar los gates de compatibilidad y proceder con la promoción
`v0.1.0` expresamente autorizada, sujeta al CI del commit de cierre y del tag.

## Recomendación ejecutiva

> **APTO CONDICIONAL para `v0.1.0`: los gates de compatibilidad pasaron y existe autorización expresa; falta que el commit de cierre y el CI del tag terminen verdes.**

El alcance está registrado en D-0006 y `CLI-CONTRACT-0.1.md`. El CI remoto #35
del commit `a67f3e8` terminó en **success**: matriz Linux/Windows/macOS,
MSRV/stable, `CARGO_TARGET_DIR`, builds fríos, pruebas, cobertura, Clippy,
formato, documentación, validación PDF con qpdf y MuPDF, y publicación de Pages.
El CI #36 de `c686e04` también terminó en **success**. `tools/check-all.sh` y los
gates locales pasaron. La autorización de promoción se recibió; no se publicará
hasta que los gates del nuevo commit y del tag confirmen el cierre.

## Revisión de las fases 92–98

| Fase | Evidencia local | Estado de preparación |
|---|---|---|
| 92 · GOB-08 — Compatibilidad | `tools/check-compatibility-audit.py` y tests de contrato: CLI, JSON, LSP y contenido semántico; APIs Rust, Docker y extensión VS Code quedan fuera. | **PASS local y remoto.** |
| 93 · DOC-15 — Migración | `tools/check-migration-guide.py` pasó; la guía distingue cambios del contrato CLI de cambios de fuente `.dur`. | **PASS local.** |
| 94 · DOC-14 — Sitio | `tools/build-docs-site.py`: seis páginas, enlaces locales y dos builds idénticos en `target/docs-site`. | **PASS local.** |
| 95 · ING-17 — Publicación | CI run #35 publicó el sitio tras pasar los gates; permisos y job aislado verificados. | **PASS remoto en `a67f3e8`.** |
| 96 · ING-18 — Build frío | CI #35 ejecutó tres builds aislados; el gate de máximo `<120.000 ms` pasó. | **PASS remoto en `a67f3e8`.** |
| 97 · ING-22 — `CARGO_TARGET_DIR` | `tools/check-all.sh` local y job dedicado de CI #35 probaron rutas default, relativas, absolutas y con espacios. | **PASS local y remoto en `a67f3e8`.** |
| 98 · ING-23 — ADR | `tools/check-adrs.py` y la auditoría documental pasaron; decisión D-0006 añade el alcance 0.1.x a `docs/DECISIONS.md`. | **PASS local.** |

## Evidencia de gates locales

- `CARGO_PROFILE_TEST_DEBUG=0 bash tools/check-all.sh`: **PASS en el working tree
  actual**; pruebas del workspace, 30 casos conformes, 14/14 fixtures
  malformados, verificadores documentales, build reproducible del sitio y
  determinismo (32 archivos idénticos; cero fallos).
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: **PASS**.
- `cargo fmt -p durero-cli -- --config-path /tmp/durero-rustfmt.toml --check`:
  **PASS** para el crate CLI; los tres archivos Rust modificados se formatearon
  con esa configuración temporal. El `cargo fmt --all` no es un gate limpio:
  reporta diferencias preexistentes en `/home/user/abada-src`, que está fuera del
  alcance y no se modificó. `git diff --check` pasó.
- Evidencia previa de cobertura: `cargo llvm-cov --workspace
  --summary-only --ignore-filename-regex 'abada-src'` reportó **84.91 % de líneas**
  (12.112 instrumentadas, 10.284 cubiertas). CI #35 volvió a ejecutar el gate
  ≥80 % y pasó para `a67f3e8`.
- `cargo doc --workspace --no-deps --locked`: **PASS** en CI #35, sin warnings.
- CI remoto [run #35](https://github.com/omarPVP123131/Durero/actions/runs/50570152746)
  en `a67f3e8`: **success**, incluidos Ubuntu Linux, Windows, macOS, MSRV 1.85.1,
  stable, builds fríos, `CARGO_TARGET_DIR`, tests, Clippy, formato, Docker,
  validación PDF con qpdf/MuPDF, documentación y publicación de Pages. El job de
  Release figura **skipped**, como corresponde: no se solicitó release. El sitio
  está publicado en [omarpvp123131.github.io/Durero](https://omarpvp123131.github.io/Durero/).

## Condiciones de promoción

1. La revisión local del diff, `git diff --check` y `cargo fmt -p durero-cli
   -- --config-path /tmp/durero-rustfmt.toml --check` pasaron. CI #35 pasó el
   formato remoto. El `cargo fmt --all` local sigue mostrando diferencias
   preexistentes fuera de Durero en `/home/user/abada-src`, que no se modifica.
2. CI #35/#36 pasaron multiplataforma y con validación PDF externa; correr de
   nuevo los gates completos tras cambiar versión y notas.
3. Crear el tag `v0.1.0` solo después de que CI del commit de cierre pase; el
   workflow del tag vuelve a validar y publica release/tarball/checksum solo en
   verde.
4. `.dur` conserva v1.1 y no cambia. La autorización cubre solo esta promoción
   `v0.1.0`, no versiones posteriores.

## Límite de autorización

Se recibió autorización expresa para actualizar `Cargo.toml`/`Cargo.lock`, cerrar
`CHANGELOG.md` y migración, crear el tag `v0.1.0` y publicar el GitHub Release
solo tras gates verdes. No se cambia `.dur`, Abada ni se publica en crates.io.
