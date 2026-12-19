# Revisión de preparación beta — decisión: NO APTO

**Fecha de revisión:** 2026-12-17  
**Base local revisada:** `d9638bf` (fases 92–98 de Sprint 9)  
**Objetivo:** evaluar la preparación para una posible `0.1.0`; esta revisión no
promueve ni autoriza una release.

## Recomendación ejecutiva

> **NO APTO para promover o etiquetar `0.1.0` con la evidencia disponible.**

Las compuertas remotas de Linux, Windows y macOS terminaron correctamente en el
CI run #33: build frío, `CARGO_TARGET_DIR`, matriz de toolchain, pruebas,
cobertura, validación PDF, Clippy, formato y documentación. Pages también se
publicó correctamente y el sitio responde en
[omarpvp123131.github.io/Durero](https://omarpvp123131.github.io/Durero/). La
recomendación sigue siendo **NO APTO para promover `0.1.0`** hasta que se
seleccione explícitamente qué CLI/API/formatos se comprometen como contrato
beta; esta revisión no convierte superficies candidatas en promesas.

## Revisión de las fases 92–98

| Fase | Evidencia local | Estado de preparación |
|---|---|---|
| 92 · GOB-08 — Compatibilidad | `tools/check-compatibility-audit.py`: CLI, crates y diagnósticos cotejados; APIs Rust y formatos se mantienen sin compromiso nuevo de estabilidad. | **Completa como inventario.** Falta decidir el contrato cerrado de `0.1.0`. |
| 93 · DOC-15 — Migración | `tools/check-migration-guide.py` pasa; explica que la base `0.0.10` no identifica cambios de fuente obligatorios y distingue esto de una garantía futura. | **Completa como guía de trabajo.** Debe cotejarse contra el changelog/contrato que se autorice al cerrar la versión. |
| 94 · DOC-14 — Sitio | `tools/build-docs-site.py`: seis páginas, enlaces locales y dos builds idénticos en `target/docs-site`. | **Completa localmente.** |
| 95 · ING-17 — Publicación | `tools/check-pages-workflow.py` confirma artefacto, job aislado y permisos acotados. CI run #33 desplegó Pages correctamente; el sitio está publicado. | **PASS remoto.** |
| 96 · ING-18 — Build frío | Reporte local: 7.877 / 7.689 / 7.655 ms; mediana **7.689 ms**, máximo **7.877 ms**. El job frío `ubuntu-latest` del CI #32 pasó el umbral <120.000 ms. | **PASS local y remoto.** |
| 97 · ING-22 — `CARGO_TARGET_DIR` | `CARGO_TARGET_DIR=/tmp/durero-target-EzWUmr bash tools/check-all.sh`: `check-all: OK`; resolver prueba default, relativo, absoluto, espacios y cambio de cwd. El smoke remoto del CI #32 también pasó. | **PASS local y remoto.** |
| 98 · ING-23 — ADR | Tres ADRs técnicos con índice, fecha, estado, contexto, alternativas, consecuencias y referencias; `tools/check-adrs.py` pasa. | **Completa localmente.** `docs/DECISIONS.md` conserva su función de gobernanza. |

## Evidencia de gates locales

- `bash tools/check-all.sh`: **PASS**, incluidos tests del workspace, 30 casos
  conformes, 14/14 fixtures malformados, verificadores documentales y
  determinismo (32 archivos idénticos; cero fallos).
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: **PASS**.
- `cargo fmt -p <crate> -- --check` para cada uno de los cinco crates del
  workspace, usando el config de rustfmt del entorno: **PASS**.
- `cargo llvm-cov --workspace --summary-only --ignore-filename-regex 'abada-src'`:
  **84.91 % de líneas** (12.112 líneas instrumentadas, 10.284 cubiertas), sobre
  el gate ≥80 %. La cobertura de CI del run #33 también pasó.
- `cargo doc --workspace --no-deps --locked`: **PASS**; se generó la
  documentación de los cinco crates.
- `bash tools/bench-release.sh`: **PASS**; binario release de 2.636.184 bytes
  (2,64 MB decimal), LTO/strip; cinco rondas por ejemplo, reporte en
  `target/release-benchmark.md`. El máximo medido de la fase total fue 227,770 ms
  para `revista-portix`; no hay un umbral de latencia aprobado para este banco.
- CI remoto [run #33](https://github.com/omarPVP123131/Durero/actions/runs/50535122291)
  ejecutado en `7fc9c53`: **todos los jobs pasaron**, incluidos Ubuntu Linux,
  Windows, macOS, build frío, smoke de `CARGO_TARGET_DIR`, cobertura ≥80 %,
  `cargo doc`, validación PDF con qpdf/MuPDF y publicación de Pages. El sitio
  desplegado está disponible en
  [omarpvp123131.github.io/Durero](https://omarpvp123131.github.io/Durero/).

## Condiciones para cambiar la recomendación

1. Aprobar explícitamente qué comandos/flags, elementos de API Rust,
   diagnósticos y propiedades de salida forman el contrato de `0.1.x`; mantener
   experimentales los elementos no seleccionados.
2. Alinear changelog y guía de migración con ese contrato aprobado y revisar
   incompatibilidades reales contra la auditoría.
3. Repetir los gates afectados después de cualquier cambio y registrar una nueva
   recomendación. CI #33 y Pages ya están verdes en el commit `7fc9c53`.
4. La promoción requiere autorización posterior y expresa; esta revisión no
   cambia versión, crea tag ni publica un release.

## Límite de autorización

Esta fase no cambia `Cargo.toml`, no completa un changelog de release, no crea
un tag, no publica un release y no cambia `.dur`. La eventual promoción exige
una autorización posterior y expresa.
