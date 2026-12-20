# Revisión de preparación beta — decisión: NO APTO

**Fecha de revisión:** 2026-12-17  
**Base revisada:** commit `a67f3e8` (contrato 0.1.x; CI remoto #35 completo)
**Objetivo:** evaluar la preparación para una posible `0.1.0`; esta revisión no
promueve ni autoriza una release.

## Recomendación ejecutiva

> **NO APTO para promover o etiquetar `0.1.0` con la evidencia disponible.**

La selección del alcance para `0.1.x` está documentada en D-0006 y
`CLI-CONTRACT-0.1.md`. El CI remoto #35 del commit `a67f3e8` terminó en **success**:
matriz Linux/Windows/macOS, MSRV/stable, `CARGO_TARGET_DIR`, builds fríos,
pruebas, cobertura, Clippy, formato, documentación, validación PDF con qpdf y
MuPDF, y publicación de Pages. `tools/check-all.sh` y los gates locales también
pasaron. Esto demuestra que las garantías elegidas superaron los gates, pero no
autoriza promoción: la recomendación sigue **NO APTO para promover o etiquetar
`0.1.0`** hasta una autorización expresa para versión/tag/release.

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

## Condiciones para cambiar la recomendación

1. La revisión local del diff, `git diff --check` y `cargo fmt -p durero-cli
   -- --config-path /tmp/durero-rustfmt.toml --check` pasaron. CI #35 pasó el
   formato remoto. `cargo fmt --all --check` local detecta formato preexistente
   fuera de Durero en `/home/user/abada-src`; no se modificó por estar fuera del
   alcance.
2. Los gates remotos multiplataforma y la validación PDF externa pasaron en CI
   #35; si cambia el código, repetirlos en un commit posterior.
3. La evaluación beta registra esos resultados; no quedan gates seleccionados
   pendientes en el commit revisado.
4. La promoción requiere autorización posterior y expresa; esta revisión no
   cambia versión, crea tag ni publica un release.

## Límite de autorización

Esta fase no cambia `Cargo.toml`, no completa un changelog de release, no crea
un tag, no publica un release y no cambia `.dur`. La eventual promoción exige
una autorización posterior y expresa.
