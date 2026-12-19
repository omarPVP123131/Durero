# Revisión de preparación beta — decisión: NO APTO

**Fecha de revisión:** 2026-12-17  
**Base local revisada:** `d9638bf` (fases 92–98 de Sprint 9)  
**Objetivo:** evaluar la preparación para una posible `0.1.0`; esta revisión no
promueve ni autoriza una release.

## Recomendación ejecutiva

> **NO APTO para promover o etiquetar `0.1.0` con la evidencia disponible.**

Las compuertas Linux locales y los jobs remotos de build frío, `CARGO_TARGET_DIR`,
matriz de toolchain y pruebas/cobertura/PDF terminaron correctamente en CI run
#32. El único fallo fue el deploy de Pages: GitHub devolvió 404 porque Pages aún
no estaba habilitado al momento de ese run; el usuario confirma que ya lo activó,
por lo que falta validar un nuevo deploy. También se está extendiendo CI nativo
a Windows y macOS, pendiente de ejecutar. La clasificación de compatibilidad
deja explícitamente pendiente que el cierre de `0.1.0` seleccione el contrato de
CLI/API y formatos; esta revisión no convierte superficies candidatas en promesas.

## Revisión de las fases 92–98

| Fase | Evidencia local | Estado de preparación |
|---|---|---|
| 92 · GOB-08 — Compatibilidad | `tools/check-compatibility-audit.py`: CLI, crates y diagnósticos cotejados; APIs Rust y formatos se mantienen sin compromiso nuevo de estabilidad. | **Completa como inventario.** Falta decidir el contrato cerrado de `0.1.0`. |
| 93 · DOC-15 — Migración | `tools/check-migration-guide.py` pasa; explica que la base `0.0.10` no identifica cambios de fuente obligatorios y distingue esto de una garantía futura. | **Completa como guía de trabajo.** Debe cotejarse contra el changelog/contrato que se autorice al cerrar la versión. |
| 94 · DOC-14 — Sitio | `tools/build-docs-site.py`: seis páginas, enlaces locales y dos builds idénticos en `target/docs-site`. | **Completa localmente.** |
| 95 · ING-17 — Publicación | `tools/check-pages-workflow.py` confirma artefacto, job aislado y permisos acotados. CI run #32 llegó al deploy, que falló con 404 porque Pages no estaba habilitado entonces. | **Configuración lista; repetir deploy ahora que el usuario habilitó Pages.** |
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
  el gate ≥80 %. El workflow remoto de cobertura aún no se ejecutó sobre estos
  commits.
- `cargo doc --workspace --no-deps --locked`: **PASS**; se generó la
  documentación de los cinco crates.
- `bash tools/bench-release.sh`: **PASS**; binario release de 2.636.184 bytes
  (2,64 MB decimal), LTO/strip; cinco rondas por ejemplo, reporte en
  `target/release-benchmark.md`. El máximo medido de la fase total fue 227,770 ms
  para `revista-portix`; no hay un umbral de latencia aprobado para este banco.
- CI remoto [run #32](https://github.com/omarPVP123131/Durero/actions/runs/50531483576)
  ejecutado en `fe737d7`: build frío, `CARGO_TARGET_DIR`, matriz Rust,
  `check-all`, cobertura ≥80 %, `cargo doc`, validación PDF con qpdf/MuPDF,
  benchmarks y verificaciones Linux pasaron. Solo falló el job de deploy Pages
  con 404 porque el sitio todavía no estaba habilitado. El usuario confirma que
  ya activó Pages; el nuevo run también incorporará CI nativo Windows/macOS y
  queda pendiente de su resultado.

## Condiciones para cambiar la recomendación

1. Obtener CI verde en la revisión actual: build frío `ubuntu-latest`, compuerta
   con `CARGO_TARGET_DIR` temporal, cobertura, validación independiente PDF y
   compilación/tests/clippy/formato/docs en Windows y macOS.
2. Confirmar Pages habilitado con GitHub Actions y observar un deploy correcto
   desde `main`, o acordar otro destino y actualizar la decisión de publicación.
3. Antes del cierre de versión, aprobar explícitamente qué comandos/flags,
   elementos de API Rust, diagnósticos y propiedades de salida son contrato de
   `0.1.x`; mantener experimentales los elementos no seleccionados. Actualizar
   changelog y guía de migración solo contra ese contrato aprobado.
4. Repetir los gates afectados después de cualquier cambio y registrar una nueva
   recomendación. La aprobación requiere evidencia completa, no basta el estado
   de este documento.

## Límite de autorización

Esta fase no cambia `Cargo.toml`, no completa un changelog de release, no crea
un tag, no publica un release y no cambia `.dur`. La eventual promoción exige
una autorización posterior y expresa.
