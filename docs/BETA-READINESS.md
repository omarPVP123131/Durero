# Revisión de preparación beta — decisión: NO APTO

**Fecha de revisión:** 2026-12-17  
**Base local revisada:** `d9638bf` (fases 92–98 de Sprint 9)  
**Objetivo:** evaluar la preparación para una posible `0.1.0`; esta revisión no
promueve ni autoriza una release.

## Recomendación ejecutiva

> **NO APTO para promover o etiquetar `0.1.0` con la evidencia disponible.**

La mayoría de las compuertas reproducibles locales terminó correctamente,
incluidos tests, cobertura, documentación Rust, Clippy y benchmarks. Sin
embargo, la validación PDF independiente no se pudo ejecutar porque este entorno
no tiene `qpdf` ni `mutool`; los jobs CI de `ubuntu-latest` para build en frío y
`CARGO_TARGET_DIR` todavía no han corrido sobre estos commits porque la rama no
se ha publicado. Tampoco se verificó el ajuste de GitHub Pages en el repositorio
remoto. Esos elementos requieren evidencia, no suposiciones. La clasificación de
compatibilidad además deja explícitamente pendiente que el cierre de `0.1.0`
seleccione el contrato de CLI/API y de formatos; esta revisión no convierte las
superficies candidatas en promesas.

## Revisión de las fases 92–98

| Fase | Evidencia local | Estado de preparación |
|---|---|---|
| 92 · GOB-08 — Compatibilidad | `tools/check-compatibility-audit.py`: CLI, crates y diagnósticos cotejados; APIs Rust y formatos se mantienen sin compromiso nuevo de estabilidad. | **Completa como inventario.** Falta decidir el contrato cerrado de `0.1.0`. |
| 93 · DOC-15 — Migración | `tools/check-migration-guide.py` pasa; explica que la base `0.0.10` no identifica cambios de fuente obligatorios y distingue esto de una garantía futura. | **Completa como guía de trabajo.** Debe cotejarse contra el changelog/contrato que se autorice al cerrar la versión. |
| 94 · DOC-14 — Sitio | `tools/build-docs-site.py`: seis páginas, enlaces locales y dos builds idénticos en `target/docs-site`. | **Completa localmente.** |
| 95 · ING-17 — Publicación | `tools/check-pages-workflow.py` confirma artefacto, job aislado y permisos acotados. | **Configuración lista; despliegue real pendiente.** No se confirmó que Pages esté habilitado con Actions en el repositorio remoto. |
| 96 · ING-18 — Build frío | Reporte local: 7.877 / 7.689 / 7.655 ms; mediana **7.689 ms**, máximo **7.877 ms**, umbral <120.000 ms. | **PASS local; evidencia normativa de `ubuntu-latest` pendiente.** |
| 97 · ING-22 — `CARGO_TARGET_DIR` | `CARGO_TARGET_DIR=/tmp/durero-target-EzWUmr bash tools/check-all.sh`: `check-all: OK`; resolver también prueba default, relativo, absoluto, espacios y cambio de cwd. | **PASS local; job smoke remoto pendiente.** |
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
- `bash tools/check-pdf-integrity.sh`: **NO EJECUTADO**. El comando detuvo la
  comprobación al no encontrar `qpdf` (y `mutool` tampoco está instalado). Los
  tests internos que emiten PDF sí pasaron; no sustituyen parsers independientes.
- CI remoto y publicación: **PENDIENTES**. El primer push de la revisión disparó
  [run #31](https://github.com/omarPVP123131/Durero/actions/runs/50530437174),
  que GitHub rechazó antes de iniciar jobs: `runner.temp` no está disponible en
  `jobs.<job_id>.env`. La ruta del smoke se corrigió localmente a
  `/tmp/durero-custom-target`; el commit correctivo y su nuevo run aún están
  pendientes. Tampoco se confirmó que Pages esté configurado.

## Condiciones para cambiar la recomendación

1. Publicar los commits mediante un flujo con credenciales autorizadas y obtener
   CI verde en la revisión actual: build frío `ubuntu-latest`, compuerta con
   `CARGO_TARGET_DIR` temporal, cobertura y validación independiente PDF.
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
