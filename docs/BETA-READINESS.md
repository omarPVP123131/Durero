# Revisión de preparación beta — decisión: NO APTO

**Fecha de revisión:** 2026-12-17  
**Base local revisada:** working tree posterior a la selección del contrato 0.1.x (fases 92–98 de Sprint 9)
**Objetivo:** evaluar la preparación para una posible `0.1.0`; esta revisión no
promueve ni autoriza una release.

## Recomendación ejecutiva

> **NO APTO para promover o etiquetar `0.1.0` con la evidencia disponible.**

Las compuertas remotas de Linux, Windows y macOS terminaron correctamente en el
CI run #33 (commit `7fc9c53`), y Pages está publicado. La selección de alcance
para `0.1.x` ya quedó documentada en D-0006 y `CLI-CONTRACT-0.1.md`; esa decisión
no equivale a evidencia de que todas las garantías pasen sus gates. Los cambios
locales posteriores pasaron los gates locales listados abajo,
incluidos el build reproducible del sitio y `tools/check-all.sh`. La revisión
local del diff, `git diff --check` y formato del crate CLI también están
completos. Falta un CI remoto nuevo sobre un commit publicado y cerrar los gates
externos. La recomendación se mantiene **NO APTO para promover `0.1.0`** hasta
completar esas condiciones.

## Revisión de las fases 92–98

| Fase | Evidencia local | Estado de preparación |
|---|---|---|
| 92 · GOB-08 — Compatibilidad | `tools/check-compatibility-audit.py`: CLI, reportes JSON, LSP y contenido semántico cotejados; APIs Rust, Docker y extensión VS Code quedan fuera del contrato elegido. | **Inventario y alcance elegidos.** Las garantías aún requieren gates completos. |
| 93 · DOC-15 — Migración | `tools/check-migration-guide.py` pasó; la guía distingue cambios del contrato CLI de cambios de fuente `.dur`. | **PASS local.** |
| 94 · DOC-14 — Sitio | `tools/build-docs-site.py`: seis páginas, enlaces locales y dos builds idénticos en `target/docs-site`. | **PASS local.** |
| 95 · ING-17 — Publicación | `tools/check-pages-workflow.py` confirma artefacto, job aislado y permisos acotados. CI run #33 desplegó Pages correctamente; el sitio está publicado. | **PASS remoto.** |
| 96 · ING-18 — Build frío | Reporte local: 7.877 / 7.689 / 7.655 ms; mediana **7.689 ms**, máximo **7.877 ms**. El job frío `ubuntu-latest` del CI #32 pasó el umbral <120.000 ms. | **PASS local y remoto.** |
| 97 · ING-22 — `CARGO_TARGET_DIR` | `CARGO_TARGET_DIR=/tmp/durero-target-EzWUmr bash tools/check-all.sh`: `check-all: OK`; resolver prueba default, relativo, absoluto, espacios y cambio de cwd. El smoke remoto del CI #32 también pasó. | **PASS local y remoto.** |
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
- Evidencia anterior al working tree actual: `cargo llvm-cov --workspace
  --summary-only --ignore-filename-regex 'abada-src'`: **84.91 % de líneas**
  (12.112 instrumentadas, 10.284 cubiertas), sobre el gate ≥80 %; la cobertura
  del CI #33 también pasó. No se volvió a medir cobertura tras estos cambios.
- Evidencia anterior: `cargo doc --workspace --no-deps --locked`: **PASS** para
  los cinco crates; no se volvió a ejecutar en este working tree.
- Evidencia anterior: `bash tools/bench-release.sh` pasó; binario release de
  2.636.184 bytes (2,64 MB decimal), LTO/strip; cinco rondas por ejemplo,
  reporte en `target/release-benchmark.md`. El máximo de fase total fue 227,770
  ms para `revista-portix`; no hay umbral de latencia aprobado y no se volvió a
  medir en este working tree.
- CI remoto [run #33](https://github.com/omarPVP123131/Durero/actions/runs/50535122291)
  ejecutado en `7fc9c53`: **todos los jobs pasaron en ese commit**, incluidos
  Ubuntu Linux, Windows, macOS, build frío, smoke de `CARGO_TARGET_DIR`, cobertura
  ≥80 %, `cargo doc`, validación PDF con qpdf/MuPDF y publicación de Pages. No
  valida los cambios locales posteriores; se requiere un CI nuevo tras push
  autorizado. El sitio publicado está en
  [omarpvp123131.github.io/Durero](https://omarpvp123131.github.io/Durero/).

## Condiciones para cambiar la recomendación

1. La revisión local del diff, `git diff --check` y `cargo fmt -p durero-cli
   -- --config-path /tmp/durero-rustfmt.toml --check` pasaron. `cargo fmt --all
   --check` detecta formato preexistente fuera del repositorio Durero en
   `/home/user/abada-src`; corregirlo requeriría autorización separada y no forma
   parte de este alcance.
2. Obtener CI remoto multiplataforma y validación PDF externa en un commit que
   incluya estos cambios; el CI #33 del commit `7fc9c53` no los cubre.
3. Registrar la evidencia de gates externos que no estén disponibles localmente
   y actualizar esta recomendación según sus resultados.
4. La promoción requiere autorización posterior y expresa; esta revisión no
   cambia versión, crea tag ni publica un release.

## Límite de autorización

Esta fase no cambia `Cargo.toml`, no completa un changelog de release, no crea
un tag, no publica un release y no cambia `.dur`. La eventual promoción exige
una autorización posterior y expresa.
